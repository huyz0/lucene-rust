# Join ordinals and target queries

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pjoin2-pjoin2_verbose"></a>
## Pjoin2 verbose

Java forwards the sorted-set dictionary size and returns the looked-up ordinal bytes after printing them. Rust reads the count on leaf setup and resolves terms when draining ordinal state.

No corresponding verbose output hook located in the Rust join collectors. Logging cost is specific to Java's diagnostic wrapper.

**Compared paths** · GenericTermsCollector.java:101–111 ↔ join/query_time.rs:398–411,435–456,626–640

**Commits** · `5c90b6bee`, `faebd37bb`

- GenericTermsCollector.java L101 (`java/join/src/java/org/apache/lucene/search/join/GenericTermsCollector.java#L101`) · M29372, M29373

<a id="pjoin2-pjoin2_sv"></a>
## Pjoin2 sv

Select a term-only collector for no scores, otherwise aggregate by score mode. Java selects an average subclass. Rust uses separate sum and count state in one scored type and emits term and score arrays together.

Single-valued factory. The Rust ordinal drain changes intermediate term numbering while maintaining the pairing.

**Compared paths** · GenericTermsCollector.java:116–130 ↔ join/query_time.rs:542–578,603–616,954–996

**Commits** · `5c90b6bee`, `faebd37bb`, `e36f1e0b8`

- GenericTermsCollector.java L116 (`java/join/src/java/org/apache/lucene/search/join/GenericTermsCollector.java#L116`) · M29374

<a id="pjoin2-pjoin2_unscored"></a>
## Pjoin2 unscored

The Java adapter delegates leaf, mode and collected term access and rejects score requests. Rust sends the unscored collector directly through the leaf driver and consumes the result as terms plus ordering. Finish scans ordinal words and resolves marked values.

There is no scores accessor on this Rust collector. Per-leaf storage depends on the entire dictionary even for sparse matches.

**Compared paths** · GenericTermsCollector.java:132–155 ↔ join/query_time.rs:353–376,393–456,967–980, leaf_collector.rs:204–212

**Commits** · `5c90b6bee`, `faebd37bb`, `e36f1e0b8`

- GenericTermsCollector.java L132 (`java/join/src/java/org/apache/lucene/search/join/GenericTermsCollector.java#L132`) · M29375, M29376, M29377, M29378, M29379

<a id="pjoin2-pjoin2_manager"></a>
## Pjoin2 manager

Java shares atomic words among collectors, retrying a word update until set, then copies all words in reduction. Rust gives each slice a membership bitset and ORs each into a new result.

Local writes avoid atomic contention. Temporary word storage and reduction work depend on slice count and global cardinality.

**Compared paths** · GlobalOrdinalsCollectorManager.java:49–58,84–104 ↔ join/query_time.rs:1545–1619,1976–1989, leaf_collector.rs:281–299

**Commits** · `b105b771a`

- GlobalOrdinalsCollectorManager.java L49 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsCollectorManager.java#L49`) · M29380, M29381, M29386, M29387

<a id="pjoin2-pjoin2_manager_leaf"></a>
## Pjoin2 manager leaf

Collect every source match without score use. Advance to the exact sorted value and set a bit only on presence, translating through the optional leaf mapping. Rust can read ordinals directly or fall back to a cursor.

A scoped Rust map also excludes out-of-scope keys. Java receives a scorer that this leaf ignores.

**Compared paths** · GlobalOrdinalsCollectorManager.java:59–80 ↔ join/query_time.rs:1494–1552,1621–1641, reader/doc_values.rs:434–474

**Commits** · `b105b771a`, `107b42380`, `1651c7133`

- GlobalOrdinalsCollectorManager.java L59 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsCollectorManager.java#L59`) · M29382, M29383, M29384, M29385

<a id="pjoin2-pjoin2_plain_record"></a>
## Pjoin2 plain record

Store membership, field, map and both source and target queries. Java caches a byte estimate including membership and prints a short field label. Rust shares membership and leaf positions and includes nested queries and arc address in debug output.

No corresponding cached query byte estimate located. Java binds the top context, Rust records segment identity.

**Compared paths** · GlobalOrdinalsQuery.java:61–84,127–135 ↔ join/query_time.rs:1467–1491,1817–1840,1971–1989

**Commits** · `5c90b6bee`, `e36f1e0b8`, `b105b771a`

- GlobalOrdinalsQuery.java L61 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsQuery.java#L61`) · M29388, M29394, M29395

<a id="pjoin2-pjoin2_plain_identity"></a>
## Pjoin2 plain identity

Java equality and hashing depend on class, field, both queries and reader context. Rust compares the queries, field and membership with a pointer shortcut and checks scoped map identity. Structural hashing includes the membership words.

Structural hashes index potential matches in Boolean processing. Equality remains decisive.

**Compared paths** · GlobalOrdinalsQuery.java:105–125 ↔ join/query_time.rs:1841–1855, query/partial.rs:26–40,196–200

**Commits** · `5c90b6bee`, `1651c7133`, `3f59e1f06`

- GlobalOrdinalsQuery.java L105 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsQuery.java#L105`) · M29391, M29392, M29393

<a id="pjoin2-pjoin2_visitors"></a>
## Pjoin2 visitors

Both Java variants and the Rust public visitor treat these resolved joins as leaves. Rust's separate internal child traversal exposes the target for preparation.

Public leaf visitation alone does not identify every query consulted during execution.

**Compared paths** · GlobalOrdinalsQuery.java:86–89, GlobalOrdinalsWithScoreQuery.java:91–94 ↔ query_visitor.rs:509–585, extended_query.rs:267–281

**Commits** · `2e0ed42ae`, `5c90b6bee`

- GlobalOrdinalsQuery.java L86 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsQuery.java#L86`) · M29389
- GlobalOrdinalsWithScoreQuery.java L91 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreQuery.java#L91`) · M29451

<a id="pjoin2-pjoin2_weight"></a>
## Pjoin2 weight

Build the target approximation without scores and wrap ordinal confirmation at a constant boost. Java validates top-reader identity before building its weight. Rust checks leaf membership after obtaining a target scorer. Both exclude ordinary query-result caching.

For a single unmapped leaf with an eligible term target Rust also has an independently cached target column. Caller preparation and cache admission matter.

**Compared paths** · GlobalOrdinalsQuery.java:91–103,141–144,172–205 ↔ join/query_time.rs:1971–1989, exec/query_join.rs:550–699, segment_cacheable.rs:64–66

**Commits** · `5c90b6bee`, `e36f1e0b8`, `faebd37bb`, `35fed5e71`

- GlobalOrdinalsQuery.java L91 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsQuery.java#L91`) · M29390, M29396, M29398, M29399

<a id="pjoin2-pjoin2_explain"></a>
## Pjoin2 explain

Java reads the requested sorted value, maps it if needed and reports membership plus the key. This path does not ask the target approximation. Rust checks the reader in its extended explanation hook and otherwise defers to the caller.

The hook reports a missing reader in a readerless context. This comparison concerns explanation rather than the scorer.

**Compared paths** · GlobalOrdinalsQuery.java:146–170 ↔ exec/query_join.rs:819–828, index_searcher.rs:945–984, join/query_time.rs:41–44

**Commits** · `5c90b6bee`

- GlobalOrdinalsQuery.java L146 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsQuery.java#L146`) · M29397

<a id="pjoin2-pjoin2_mapped"></a>
## Pjoin2 mapped

Java confirms exact ordinal presence, translates each candidate and tests global membership at reported cost 100. Rust keeps that plan for scoped or cheap targets and can instead pretranslate a full dictionary to local bits at the four-times-cost threshold.

Upfront translation trades a dictionary pass for simpler document checks. Constant-score approximations can also be confirmed in batches.

**Compared paths** · GlobalOrdinalsQuery.java:213–246 ↔ exec/query_join.rs:364–368,385–470,472–539,668–690

**Commits** · `5c90b6bee`, `faebd37bb`, `107b42380`, `1651c7133`

- GlobalOrdinalsQuery.java L213 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsQuery.java#L213`) · M29400, M29401, M29402, M29403

<a id="pjoin2-pjoin2_unmapped"></a>
## Pjoin2 unmapped

Use local ordinal identity, reject missing values and test membership on target documents. Match cost is 100. Rust wraps the iterator for constant-score competitiveness.

Unmapped two-phase case. Eligible cached term targets can follow the separate column path.

**Compared paths** · GlobalOrdinalsQuery.java:253–280 ↔ exec/query_join.rs:385–396,472–495,654–668,690–701

**Commits** · `5c90b6bee`, `faebd37bb`, `107b42380`

- GlobalOrdinalsQuery.java L253 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsQuery.java#L253`) · M29404, M29405, M29406, M29407

<a id="pjoin2-pjoin2_collector_shape"></a>
## Pjoin2 collector shape

Reject scored cardinality above the signed integer limit. Track membership separately and apply inclusive occurrence bounds only if minimum exceeds one or maximum is finite. Allocate count slots for averaging or bounds, and narrow final scores to float.

A candidate must first be marked. The Rust precision setting follows the configured Lucene host version.

**Compared paths** · GlobalOrdinalsWithScoreCollector.java:43–81 ↔ join/query_time.rs:1646–1685,1706–1766

**Commits** · `5c90b6bee`, `e36f1e0b8`, `8f84e60f4`, `765f4159c`

- GlobalOrdinalsWithScoreCollector.java L43 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreCollector.java#L43`) · M29408, M29409, M29410

<a id="pjoin2-pjoin2_score_hooks"></a>
## Pjoin2 score hooks

Java declares abstract score-combination and initialization hooks and selects an ordinal-map or segment collector per leaf. Rust branches on the mode for initialization and updates and binds a sorted reader plus optional map position. Both request exhaustive scoring for scored variants.

The abstract methods specify extension points without executable bodies. No-score overrides are separate.

**Compared paths** · GlobalOrdinalsWithScoreCollector.java:83–101 ↔ join/query_time.rs:1721–1736,1768–1809

**Commits** · `5c90b6bee`, `e36f1e0b8`, `107b42380`

- GlobalOrdinalsWithScoreCollector.java L83 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreCollector.java#L83`) · M29411, M29412, M29413, M29414

<a id="pjoin2-pjoin2_score_leaf"></a>
## Pjoin2 score leaf

Use a mapped or local ordinal only after an exact value hit. Mark membership, combine the score and increment a count when present. Java asks the installed scorer on demand. Rust's collector receives the score as an argument.

Rust shares the loop between mapped and identity cases. A scoped map may return an excluded ordinal.

**Compared paths** · GlobalOrdinalsWithScoreCollector.java:109–160 ↔ join/query_time.rs:1509–1538,1777–1810, reader/doc_values.rs:434–474

**Commits** · `5c90b6bee`, `107b42380`, `1651c7133`

- GlobalOrdinalsWithScoreCollector.java L109 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreCollector.java#L109`) · M29415, M29416, M29417, M29418, M29419, M29420

<a id="pjoin2-pjoin2_extrema"></a>
## Pjoin2 extrema

Initialize minima and maxima to positive and negative infinity respectively and update to the extremal score. Rust implements signed-zero and NaN rules on float inputs and stores the resulting value as double.

Extrema retain a selected float. They do not accumulate rounding from sums.

**Compared paths** · GlobalOrdinalsWithScoreCollector.java:165–194 ↔ join/query_time.rs:75–107,1721–1725,1796–1804

**Commits** · `5c90b6bee`, `8f84e60f4`

- GlobalOrdinalsWithScoreCollector.java L165 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreCollector.java#L165`) · M29421, M29422, M29423, M29424, M29425, M29426

<a id="pjoin2-pjoin2_sums"></a>
## Pjoin2 sums

Total and average accumulate from zero in double for 10.6. Average divides by the occurrence count at lookup before narrowing. Rust supports per-step float rounding for an older configured host.

Compare the 10.6.1 path on matching ordinals. Older-host arithmetic is intentionally selectable.

**Compared paths** · GlobalOrdinalsWithScoreCollector.java:199–233 ↔ join/query_time.rs:109–139,1673–1685,1721–1739,1795–1809

**Commits** · `8f84e60f4`, `765f4159c`

- GlobalOrdinalsWithScoreCollector.java L199 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreCollector.java#L199`) · M29427, M29428, M29429, M29430, M29431, M29432, M29433

<a id="pjoin2-pjoin2_count_only"></a>
## Pjoin2 count only

For bounded no-score joins Java ignores the scorer, marks translated or local ordinals and increments occurrences, returning a unit score with no aggregation. Rust uses empty score blocks with the same complete no-scores mode and count updates.

The unrestricted factory uses its dedicated collector manager. No-score Java's placeholder unset value is zero.

**Compared paths** · GlobalOrdinalsWithScoreCollector.java:238–294 ↔ join/query_time.rs:1673–1685,1728–1739,1768–1810,1976–2001

**Commits** · `5c90b6bee`, `b105b771a`, `e36f1e0b8`

- GlobalOrdinalsWithScoreCollector.java L238 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreCollector.java#L238`) · M29434, M29435, M29436, M29437, M29438, M29439, M29440, M29441, M29442, M29443

<a id="pjoin2-pjoin2_score_blocks"></a>
## Pjoin2 score blocks

Allocate a directory of ceiling cardinality divided by 4096 entries. First write allocates a block and initializes it to the mode's unset value. A missing block reads as unset. Rust boxes each populated fixed-size block.

One touched ordinal per block can still populate all blocks. Membership storage is separate.

**Compared paths** · GlobalOrdinalsWithScoreCollector.java:317–347 ↔ join/query_time.rs:185–229,1721–1733,1794–1805

**Commits** · `e36f1e0b8`, `8f84e60f4`

- GlobalOrdinalsWithScoreCollector.java L317 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreCollector.java#L317`) · M29444, M29445, M29446

<a id="pjoin2-pjoin2_count_blocks"></a>
## Pjoin2 count blocks

Allocate zeroed blocks of 4096 integer counters on first increment and use wrapping increment. Java reads the block directly for a known present ordinal. Rust's shared helper returns unset for an absent block.

Count lookup normally follows membership confirmation.

**Compared paths** · GlobalOrdinalsWithScoreCollector.java:354–374 ↔ join/query_time.rs:197–229,1660–1669,1733–1738,1805–1809

**Commits** · `e36f1e0b8`

- GlobalOrdinalsWithScoreCollector.java L354 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreCollector.java#L354`) · M29447, M29448, M29449

<a id="pjoin2-pjoin2_scored_record"></a>
## Pjoin2 scored record

Record both queries, join field, map, score mode, bounds and collected data. Java caches an estimate based on its own base size, referenced queries, field and map. Rust shares collected state and leaf metadata through arcs and owns the target query.

The Java expression omits explicit collector storage. No corresponding cached byte estimate located in the Rust record. Construction and later scoring are separate.

**Compared paths** · GlobalOrdinalsWithScoreQuery.java:61–89 ↔ join/query_time.rs:1862–1887,1991–2014

**Commits** · `5c90b6bee`, `e36f1e0b8`

- GlobalOrdinalsWithScoreQuery.java L61 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreQuery.java#L61`) · M29450

