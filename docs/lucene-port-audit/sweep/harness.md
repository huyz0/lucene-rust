# Cache and assertion fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="harness-harness-cache-node-limit"></a>
## Harness cache node limit

The fixture sizes a node for 32 charged sets across two segment caches. One additional insertion should evict the oldest set across both, while an oversized set should be declined and dropping a segment should return its bytes.

Rust limits individual sets as a fraction of a shared node budget. Java tracks recency by query and evicts its entries across leaves. This fixture uses distinct keys.

**Compared paths** · LRUQueryCache.java:282–370 and exec/cache/tests.rs:9–40

**Commits** · `77f7a8545`, `67c1ee8b7`, `c3a675c0d`

- tests.rs L9 (`crates/lucene-search/src/exec/cache/tests.rs#L9`) · M74332

<a id="harness-harness-cache-lifetime"></a>
## Harness cache lifetime

Setting the node budget to zero should evict even empty sets, prevent a builder from running, reject reinsertion and release table capacity. Repeated opening and dropping of 256 small caches should leave zero charged bytes and at most four registrations.

Java registers a core close listener. These Rust-specific assertions cover sequential lifetime and a zero budget.

**Compared paths** · LRUQueryCache.java:317–340,373–390,781–812 and exec/cache/tests.rs:43–80

**Commits** · `67c1ee8b7`

- tests.rs L43 (`crates/lucene-search/src/exec/cache/tests.rs#L43`) · M74333, M74334

<a id="harness-harness-cache-runs"></a>
## Harness cache runs

The helper computes cardinality and wraps a shared bitmap. A full run exercises the initial bound, a shifted bound and clipping at the end. Ten generated masks with long runs compare each sampled result against a bounded scalar scan.

The scalar oracle scans up to MAX_RUN_END_SCAN positions per probe. The generated advances are forward only.

**Compared paths** · TestBitSetIterator.java:129–140,165–194, BitSetIterator.java:106–120 and exec/cache/tests.rs:82–141

**Commits** · `44f1daa17`, `cf85e49ba`

- tests.rs L82 (`crates/lucene-search/src/exec/cache/tests.rs#L82`) · M74335, M74336, M74337

<a id="harness-harness-cache-pool"></a>
## Harness cache pool

The Rust pool fixture drops the last reference to a bitmap with two distant bits and expects one cleared 2011-bit allocation to become reusable. Dropping a document vector leaves the pool unchanged.

Java builds a fresh fixed bitmap in the referenced path. This checks reuse for one size, without measuring pool retention across sizes.

**Compared paths** · LRUQueryCache.java:556–595, BitSetIterator.java:93–119 and exec/cache/tests.rs:144–161

**Commits** · `cc90801a9`, `cf85e49ba`

- tests.rs L144 (`crates/lucene-search/src/exec/cache/tests.rs#L144`) · M74338

<a id="harness-harness-cache-constant"></a>
## Harness cache constant

Both cached representations exercise constant score and bound, equality at the threshold and exhaustion above it in pruning mode. Exact bitmap probes move the cursor on hits only and become unavailable after pruning. Sparse lists decline the shortcut.

Random access is a Rust specialization of the cached scorer. Probe cases cover negative positions, a word boundary and the end of the leaf.

**Compared paths** · ConstantScoreScorer.java:144–157, BitSetIterator.java:93–119 and exec/cache/tests.rs:172–200,590–619

**Commits** · `8cc409398`, `cf85e49ba`, `a16e2084a`

- tests.rs L172 (`crates/lucene-search/src/exec/cache/tests.rs#L172`) · M74339, M74353

<a id="harness-harness-cache-policy"></a>
## Harness cache policy

One helper supplies an unscored owned document list and the other requires an actual cache hit. The shape checks cover ordinary terms, match-all, empty composite queries, a populated Boolean, prefix and phrase.

Construction consumes the supplied document vector. The sampled shapes cover a subset of the Java policy classifications.

**Compared paths** · UsageTrackingQueryCachingPolicy.java:45–90,122–137, LRUQueryCache.java:874–884 and exec/cache/tests.rs:202–241

**Commits** · `2f9c6853d`, `7ed0c881e`, `cf85e49ba`

- tests.rs L202 (`crates/lucene-search/src/exec/cache/tests.rs#L202`) · M74340, M74341, M74342

<a id="harness-harness-cache-sparse"></a>
## Harness cache sparse

The fixture rejects a small leaf and plain term, then admits a phrase on use five. A repeated hit must avoid rebuilding. Both scorers traverse three sparse documents with zero score and no membership shortcut.

Rust uses a document list for this example. Java can use RoaringDocIdSet under its cost threshold. The example fixes leaf size at 20000 for admission.

**Compared paths** · UsageTrackingQueryCachingPolicy.java:122–137, LRUQueryCache.java:175–176,523–534,874–884 and exec/cache/tests.rs:244–283

**Commits** · `2f9c6853d`, `cf85e49ba`

- tests.rs L244 (`crates/lucene-search/src/exec/cache/tests.rs#L244`) · M74343

<a id="harness-harness-cache-opt-out"></a>
## Harness cache opt out

A warm phrase is bypassed after disabling result caching. A restricted empty view inherits the opt-out while an ordinary empty view still warms. A separate 20000-entry ordinal column remains eligible on second access.

The independent column cache and per-view switch are Rust extensions. Java exposes a searcher-level query cache setting.

**Compared paths** · IndexSearcher.java:271–287, TermOrdValComparator.java:152–161 and exec/cache/tests.rs:286–321

**Commits** · `a0f5814e7`, `1b905f246`

- tests.rs L286 (`crates/lucene-search/src/exec/cache/tests.rs#L286`) · M74344

<a id="harness-harness-cache-admissibility"></a>
## Harness cache admissibility

Six uses on an uncacheable leaf bypass construction while warming policy history. A subsequent eligible use can populate immediately, and disabling eligibility again bypasses even an existing entry.

The test models eligibility with booleans on one segment cache. Java records use once per wrapping weight.

**Compared paths** · LRUQueryCache.java:797–814,825–850 and exec/cache/tests.rs:324–357

**Commits** · `7995cf37d`, `cf85e49ba`

- tests.rs L324 (`crates/lucene-search/src/exec/cache/tests.rs#L324`) · M74345

<a id="harness-harness-cache-dense-empty"></a>
## Harness cache dense empty

A prefix with 300 consecutive hits among 20000 documents reaches admission on second use and exposes a bitmap run. Two other prefixes distinguish an absent scorer from an empty built set and then reuse the empty answer.

Costs and actual cardinality coincide in the dense example. Java selects representation by estimated scorer cost.

**Compared paths** · UsageTrackingQueryCachingPolicy.java:122–126, LRUQueryCache.java:523–534,834–850,874–884 and exec/cache/tests.rs:360–397

**Commits** · `2f9c6853d`, `5ccf4761a`, `cf85e49ba`

- tests.rs L360 (`crates/lucene-search/src/exec/cache/tests.rs#L360`) · M74346

<a id="harness-harness-cache-replace"></a>
## Harness cache replace

Sequentially inserting the same key and equivalent three-document set twice should charge exactly one entry. Java uses putIfAbsent for leaf entries.

This models duplicate builders without concurrent execution. Equal content and size do not identify which value survives.

**Compared paths** · LRUQueryCache.java:317–340,733–743 and exec/cache/tests.rs:402–411

**Commits** · `2a4b81b4a`, `cf85e49ba`, `67c1ee8b7`

- tests.rs L402 (`crates/lucene-search/src/exec/cache/tests.rs#L402`) · M74347

<a id="harness-harness-cache-evict"></a>
## Harness cache evict

The fixture exceeds the per-segment entry count, rechecks recent and expired prefixes, and uses a large result without retaining it. A second case keeps the hot entry when metadata raises a new bitmap above the segment byte limit.

Rust checks charged entry size. Java also evaluates a worst-case filter size against reader-level memory. These assertions concern retention and accounting.

**Compared paths** · LRUQueryCache.java:282–290,346–370,781–795 and exec/cache/tests.rs:414–453,734–750

**Commits** · `2f9c6853d`, `67c1ee8b7`, `eafce08e1`

- tests.rs L414 (`crates/lucene-search/src/exec/cache/tests.rs#L414`) · M74348, M74357

<a id="harness-harness-cache-columns"></a>
## Harness cache columns

Column fixtures exercise small-leaf bypass, second-use construction, shared reuse, a one-time oversized return, and a propagated builder error. Numeric accounting includes a presence bitmap. Group IDs, values, offsets, members and value order total 72 bytes in the second example.

Java comparators retrieve doc values from a leaf. Rust tests its separate column cache with synthetic lengths. Charged payload excludes transient builder work.

**Compared paths** · TermOrdValComparator.java:152–161, NumericComparator.java:100–105,145–148 and exec/cache/tests.rs:456–496,622–646

**Commits** · `bbdb8ce56`, `ca55cfc37`, `e06475fd6`, `a16e2084a`

- tests.rs L456 (`crates/lucene-search/src/exec/cache/tests.rs#L456`) · M74349, M74354

<a id="harness-harness-cache-key"></a>
## Harness cache key

Memoized formatting reuses shared text for a repeated prefix, detects a changed value at the same address, handles equal values elsewhere and exercises memo overflow. Separate map probes check equality and reuse of the text hash.

Java uses query identity by equality and hash. These examples use simple prefix debug text and ordinary map keys.

**Compared paths** · LRUQueryCache.java:293–315, UsageTrackingQueryCachingPolicy.java:149–170 and exec/cache/tests.rs:502–540

**Commits** · `ce2d21536`, `c3a675c0d`

- tests.rs L502 (`crates/lucene-search/src/exec/cache/tests.rs#L502`) · M74350, M74351

<a id="harness-harness-cache-timing"></a>
## Harness cache timing

The ignored Rust timing helper warms three prefixes in each of 100 caches. Seven samples of 2000 rounds each process 300 lookups per round and report the fastest normalized time.

The helper uses a synthetic warm workload. No timing was run and no latency estimate follows from the source.

**Compared paths** · LRUQueryCache.java:293–315,825–834 and exec/cache/tests.rs:547–587

**Commits** · `c3a675c0d`

- tests.rs L547 (`crates/lucene-search/src/exec/cache/tests.rs#L547`) · M74352

<a id="harness-harness-cache-window"></a>
## Harness cache window

Four half-open slices verify the copied words against explicit document IDs and expect the first unseen hit or the end sentinel. Unaligned starts require room for up to 65 words. Unsupported constant and sparse forms leave the cursor unchanged.

Java copies a range relative to an offset. Rust checks a word-aligned destination with explicit edge masks.

**Compared paths** · BitSetIterator.java:123–134, ReqExclBulkScorer.java:54–90 and exec/cache/tests.rs:649–685

**Commits** · `eafce08e1`

- tests.rs L649 (`crates/lucene-search/src/exec/cache/tests.rs#L649`) · M74355

<a id="harness-harness-cache-exclusion"></a>
## Harness cache exclusion

Disabled, undersized and sparse cases decline specialized exclusion caching. A dense common-term mask warms four times, then returns its cardinality and skips two cleared positions while ordinary term result caching remains bypassed.

The exclusion mask is a Rust-specific admission path. The fixture uses an almost full mask on a leaf just above minimum size.

**Compared paths** · ReqExclBulkScorer.java:54–90, UsageTrackingQueryCachingPolicy.java:56–60 and exec/cache/tests.rs:688–731

**Commits** · `eafce08e1`

- tests.rs L688 (`crates/lucene-search/src/exec/cache/tests.rs#L688`) · M74356

<a id="harness-harness-cache-total"></a>
## Harness cache total

Counted forwards collector mode and losing-hit counts while counting individual collects. With a constant score and increasing IDs, later ties lose. The fixture expects 16 scalar calls, the first ten hits and an exact total with or without every seventh document deleted.

The scalar reference visits 10000 slots. The population-count shortcut is exercised for a single constant bitmap and an exact total request.

**Compared paths** · TopScoreDocCollector.java:58–60,94–127, ConstantScoreScorer.java:144–153 and exec/cache/tests.rs:757–803

**Commits** · `e33fb6064`

- tests.rs L757 (`crates/lucene-search/src/exec/cache/tests.rs#L757`) · M74358, M74359, M74360, M74361

<a id="harness-harness-test-build"></a>
## Harness test build

A missing inner scorer yields no wrapper. BlockScore without scores forwards the inner scorer and top-level flag. Other cases use an ordinary child, a buffered score wrapper, a randomly seeded approximation or a deliberately broken scorer.

Test or asserting builds only. Java stages random seeds at weight and scorer creation. Rust draws a scorer seed from shared state, so identical random traces are outside this comparison.

**Compared paths** · RandomApproximationQuery.java:75–102, BlockScoreQueryWrapper.java:86–104, DisablingBulkScorerQuery.java:50–75 and exec/test_queries.rs:17–54

**Commits** · `4c1acbcf1`, `ac04e49f8`, `df9e0dfe5`

- test_queries.rs L17 (`crates/lucene-search/src/exec/test_queries.rs#L17`) · M75524

<a id="harness-harness-test-random-advance"></a>
## Harness test random advance

An approximation starts at minus one with a sampled verification cost below 200. For each target, the exact inner scorer advances only if behind, then the outer cursor lands between target and true hit inclusive, or exhausts with the child.

Constant extra state. Rejected candidates can add checks before the next exact match. The advertised cost remains the inner cost.

**Compared paths** · RandomApproximationQuery.java:115–122,146–154,167–172,202–231 and exec/test_queries.rs:71–107

**Commits** · `4c1acbcf1`

- test_queries.rs L71 (`crates/lucene-search/src/exec/test_queries.rs#L71`) · M75525, M75526, M75527, M75528, M75529, M75530

<a id="harness-harness-test-random-confirm"></a>
## Harness test random confirm

Confirmation rejects calls at sentinels and repeated checks on the same document, then compares cursor IDs. Score and maximum delegate. Shallow targets are raised when the exact child has already passed a false positive.

Rust delegates a run end only for coincident cursors with a single-phase child and otherwise advertises one position. Java consults its exact iterator on coincidence.

**Compared paths** · RandomApproximationQuery.java:125–144,174–199 and exec/test_queries.rs:108–150

**Commits** · `4c1acbcf1`

- test_queries.rs L108 (`crates/lucene-search/src/exec/test_queries.rs#L108`) · M75531, M75532, M75533, M75534, M75535, M75536

<a id="harness-harness-test-broken-movement"></a>
## Harness test broken movement

The negative fixtures preserve inner cost while selectively ending on advance, skipping one additional exact hit or exhausting sequential iteration after one move. They track whether advance was used for subsequent score checks.

Deliberate contract violations for test utilities. Each wrapper operation makes at most one extra exact step beyond the requested move.

**Compared paths** · TestQueryUtils.java:219–295,431–469 and exec/test_queries.rs:170–204

**Commits** · `4c1acbcf1`

- test_queries.rs L170 (`crates/lucene-search/src/exec/test_queries.rs#L170`) · M75537, M75538, M75539, M75540

<a id="harness-harness-test-broken-score"></a>
## Harness test broken score

The unstable fixture resets a per-document counter and adds one on every even score call. The mismatch fixture adds 100 only after an advance. Each raises the reported upper bound by the possible increment.

Constant extra scoring state. These perturbations are intentional inputs to consistency checks.

**Compared paths** · TestQueryUtils.java:299–351,368–415 and exec/test_queries.rs:205–231

**Commits** · `4c1acbcf1`

- test_queries.rs L205 (`crates/lucene-search/src/exec/test_queries.rs#L205`) · M75541, M75542

<a id="harness-harness-test-block-buffer"></a>
## Harness test block buffer

Exact iteration eagerly owns ordered document IDs and scores with zero-score sentinels at minus one and exhaustion. Both ports grow arrays before trimming to final length. Rust propagates errors during construction.

For H confirmed hits the final two arrays contain 8 times H plus 16 bytes of scalar data. Growth and allocator costs are additional. This is a test wrapper.

**Compared paths** · BlockScoreQueryWrapper.java:99–124 and exec/test_queries.rs:246–265

**Commits** · `ac04e49f8`

- test_queries.rs L246 (`crates/lucene-search/src/exec/test_queries.rs#L246`) · M75543

<a id="harness-harness-test-block-index"></a>
## Harness test block index

Binary search obtains an exact index or insertion point in the complete sentinel-inclusive array. Rounding down by remainder identifies a block start and wrapping addition followed by clipping gives the next boundary.

Logarithmic target lookup. Boundaries count buffered slots. The intended arithmetic uses a positive block length and indices fitting a Java integer.

**Compared paths** · BlockScoreQueryWrapper.java:159–181 and exec/test_queries.rs:268–288

**Commits** · `ac04e49f8`

- test_queries.rs L268 (`crates/lucene-search/src/exec/test_queries.rs#L268`) · M75544, M75545, M75546

<a id="harness-harness-test-block-cursor"></a>
## Harness test block cursor

Sequential movement asserts a nonterminal slot then increments the index. Advance selects the binary-search position, cost excludes both sentinels and score indexes the parallel float slice.

Current document, score and next are constant time. Arbitrary advance is logarithmic in the buffered hit count.

**Compared paths** · BlockScoreQueryWrapper.java:127–168 and exec/test_queries.rs:292–313

**Commits** · `ac04e49f8`

- test_queries.rs L292 (`crates/lucene-search/src/exec/test_queries.rs#L292`) · M75547, M75548, M75549, M75550, M75551

<a id="harness-harness-test-block-bounds"></a>
## Harness test block bounds

Shallow movement remembers its target, returns the next boundary document minus one and handles the terminal target explicitly. Maximum scanning begins at the block containing the larger of current ID and shallow target, starts at positive zero and preserves the first NaN.

One binary search plus a scan through the requested upper bound, which can encompass many buffered blocks.

**Compared paths** · BlockScoreQueryWrapper.java:183–207 and exec/test_queries.rs:316–338

**Commits** · `ac04e49f8`

- test_queries.rs L316 (`crates/lucene-search/src/exec/test_queries.rs#L316`) · M75552, M75553

<a id="harness-harness-test-block-input"></a>
## Harness test block input

An owned four-hit fixture supplies index movement, binary-search seeks, fixed cost, optional two-phase rejection of document 2, injected movement or scoring errors and an infinite upper bound.

The synthetic scores distinguish the rejected hit. This local input is designed to exercise the Java wrapper contract.

**Compared paths** · BlockScoreQueryWrapper.java:99–122, TwoPhaseIterator.java:42–106 and exec/test_queries.rs:355–397

**Commits** · `ac04e49f8`

- test_queries.rs L355 (`crates/lucene-search/src/exec/test_queries.rs#L355`) · M75554, M75555, M75556, M75557, M75558, M75559, M75560, M75561, M75562

<a id="harness-harness-test-block-cases"></a>
## Harness test block cases

Fixtures inspect eager two-phase filtering, exact retained scores and sentinel positions, block limits, terminal and empty behavior, and separate iteration and scoring failures during construction.

The expected finite block boundaries come from small explicit document lists. Error paths are checked by reading the assertions.

**Compared paths** · BlockScoreQueryWrapper.java:99–122,143–166,185–207 and exec/test_queries.rs:399–444

**Commits** · `ac04e49f8`

- test_queries.rs L399 (`crates/lucene-search/src/exec/test_queries.rs#L399`) · M75563, M75564, M75565

<a id="harness-harness-test-block-edge"></a>
## Harness test block edge

Signed zero, negative values and two distinct NaNs exercise Java maximum semantics. Eight hits plus sentinels give two 40-byte slices. An additional fixture expects failure on next after exhaustion.

The asserted total of 128 bytes assumes a 48-byte Rust object layout and excludes allocator overhead. The Java terminal guard is an assertion.

**Compared paths** · BlockScoreQueryWrapper.java:105–122,143–146,194–207 and exec/test_queries.rs:446–480

**Commits** · `ac04e49f8`

- test_queries.rs L446 (`crates/lucene-search/src/exec/test_queries.rs#L446`) · M75566, M75567, M75568

