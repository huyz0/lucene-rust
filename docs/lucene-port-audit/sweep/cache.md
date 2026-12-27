# Query and segment caches

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="cache-cache_topology"></a>
## Cache topology

Java constructs one synchronized access-order query map and a leaf identity map. Rust constructs a mutex-owned leaf map, per-leaf usage tracker and distinct column store referencing a shared node. Empty views start with fresh maps and inherit the opt-out. Debug omits entries. Allocation includes the history per leaf.

Zero node budget and explicit opt-out gate query-result use. Column reuse is a separate policy. Check concurrent flag changes separately.

**Compared paths** · LRUQueryCache.java:120–177, exec/cache.rs:151–159,212–242,446–448,626–648

**Commits** · `2f9c6853d`, `77f7a8545`, `a0f5814e7`, `1b905f246`

- LRUQueryCache.java L120 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L120`) · M20419, M20422
- cache.rs L151 (`crates/lucene-search/src/exec/cache.rs#L151`) · M74369, M74373, M74374, M74384, M74400, M74401, M74402, M74403

<a id="cache-cache_leaf_gate"></a>
## Cache leaf gate

Subject to minimum size, both require twice the leaf maxDoc strictly above the integer mean. Rust standalone explicitly declines zero leaves. Production Rust precomputes eligibility on reader membership changes. Constant time per leaf.

Boundary equality declines. Java signed int multiplication and Rust standalone usize differ in range. Do not infer the standalone helper executes in every reader.

**Compared paths** · LRUQueryCache.java:183–197, query_cache.rs:557–568, directory_reader/open_postings.rs:140–145

**Commits** · `eb76a889c`, `774c47c43`

- LRUQueryCache.java L183 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L183`) · M20423, M20424
- query_cache.rs L557 (`crates/lucene-search/src/query_cache.rs#L557`) · M79258

<a id="cache-cache_skip_factor"></a>
## Cache skip factor

Both compare floating cost divided by ten strictly above lead cost at the default. Java allows factor adjustment and stores supplier cost before building. Rust applies the comparison on deferred IndexOrDocValues clauses. O(1) given estimates.

Different supplier scopes matter. Java constructor validates the factor while setter assigns it directly. Null cached iterators can become empty iterators in the Java supplier.

**Compared paths** · LRUQueryCache.java:153–165,843–867, exec/cache.rs:57–59, exec/build.rs:1403–1415

**Commits** · `ed0f96664`, `2f9c6853d`

- LRUQueryCache.java L153 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L153`) · M20420, M20421, M20476, M20477
- cache.rs L57 (`crates/lucene-search/src/exec/cache.rs#L57`) · M74362

<a id="cache-cache_query_usage"></a>
## Cache query usage

Usage and admission are separate callbacks. Both record query hashes and compare frequencies to a threshold. Java synchronizes history access after hashing. Standalone Rust leaves usage recording to the caller while the segment map invokes it under its mutex. Expected constant policy work beyond hashing.

Java guards first use per weight. Equal counts require comparable visit patterns and histories. Policy hash collisions can affect admission independently of cache identity.

**Compared paths** · QueryCachingPolicy.java:37–45, UsageTrackingQueryCachingPolicy.java:140–182, query_cache.rs:401–403,515–542, exec/cache.rs:771–797

**Commits** · `eb76a889c`, `2f9c6853d`, `c3a675c0d`

- QueryCachingPolicy.java L37 (`java/core/src/java/org/apache/lucene/search/QueryCachingPolicy.java#L37`) · M21092, M21093
- query_cache.rs L401 (`crates/lucene-search/src/query_cache.rs#L401`) · M79242, M79243, M79254, M79255, M79257
- UsageTrackingQueryCachingPolicy.java L140 (`java/core/src/java/org/apache/lucene/search/UsageTrackingQueryCachingPolicy.java#L140`) · M21800, M21801, M21802

<a id="cache-cache_shape_policy"></a>
## Cache shape policy

Default Rust traits return ordinary shape and TermQuery opts out. The segment wrapper exposes shape flags. Java walks point-query superclasses and checks query types. Rust matches variants. Two, four and five are the respective costly, composite and ordinary thresholds.

Shape categories must be checked per variant. Java explicitly lists FieldExistsQuery. Rust has separate dense term exclusions.

**Compared paths** · UsageTrackingQueryCachingPolicy.java:33–91,122–137, query_cache.rs:416–438,505–513, exec/cache.rs:579–621

**Commits** · `eb76a889c`, `2f9c6853d`, `ed0f96664`

- UsageTrackingQueryCachingPolicy.java L33 (`java/core/src/java/org/apache/lucene/search/UsageTrackingQueryCachingPolicy.java#L33`) · M21794, M21795, M21796
- query_cache.rs L416 (`crates/lucene-search/src/query_cache.rs#L416`) · M79244, M79245, M79246, M79247
- cache.rs L579 (`crates/lucene-search/src/exec/cache.rs#L579`) · M74396, M74397, M74398

<a id="cache-cache_history_ring"></a>
## Cache history ring

Default history is 256. Java initializes sentinel counts. Rust starts an empty VecDeque and hash counts, removing an evicted hash when its count falls to zero. O(history) storage and expected constant updates.

Rust clamps zero capacity to one. Java requires at least two. Hash widths and sentinel initialization differ.

**Compared paths** · UsageTrackingQueryCachingPolicy.java:104–114, util/FrequencyTrackingRingBuffer.java:45–58, query_cache.rs:454–501

**Commits** · `eb76a889c`

- UsageTrackingQueryCachingPolicy.java L104 (`java/core/src/java/org/apache/lucene/search/UsageTrackingQueryCachingPolicy.java#L104`) · M21797, M21798
- query_cache.rs L454 (`crates/lucene-search/src/query_cache.rs#L454`) · M79248, M79249, M79250, M79251, M79252

<a id="cache-cache_text_keys"></a>
## Cache text keys

Java canonicalizes query objects for leaf identity. Rust converts text into Arc storage with a precomputed hash. Map hashing passes the u64 through directly, fallback bytes rotate and fold. Dereference borrows text. Policy hashing uses that same precomputed input. Initial text work is linear in key bytes.

A hash match still requires equal text for the result map. See S36 and S37 for semantic identity and retained-key boundaries.

**Compared paths** · LRUQueryCache.java:293–315, exec/cache.rs:462–575

**Commits** · `ce2d21536`, `c3a675c0d`

- cache.rs L462 (`crates/lucene-search/src/exec/cache.rs#L462`) · M74385, M74386, M74387, M74388, M74390, M74391, M74392, M74393, M74395

<a id="cache-cache_dv_contract"></a>
## Cache dv contract

Java delegates the wrapper contract to its input. On valid generations both permit absent fields and check for unmodified DocValues metadata on every named field, stopping at the first update. Work scales with the number of names and lookup cost.

The interface cannot establish that each caller supplied every dependency. The valid negative generation is minus one.

**Compared paths** · SegmentCacheable.java:42, index/DocValues.java:340–346, LRUQueryCache.java:935–938, segment_cacheable.rs:26–33

**Commits** · `7995cf37d`

- SegmentCacheable.java L42 (`java/core/src/java/org/apache/lucene/search/SegmentCacheable.java#L42`) · M21306
- segment_cacheable.rs L26 (`crates/lucene-search/src/segment_cacheable.rs#L26`) · M80886
- LRUQueryCache.java L935 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L935`) · M20479

<a id="cache-cache_dv_contract_fixture"></a>
## Cache dv contract fixture

Source assertions exercise 17 versus 16 Boolean clauses, a wide dismax and field existence without a reader. Construction scales with clause count.

Test method read only. It does not exercise actual update generations.

**Compared paths** · SegmentCacheable.java:42, segment_cacheable.rs:120–135

**Commits** · `7995cf37d`

- segment_cacheable.rs L120 (`crates/lucene-search/src/segment_cacheable.rs#L120`) · M80888

<a id="cache-cache_wrapping"></a>
## Cache wrapping

Java unwraps nested caching weights, initializes single-use tracking and delegates matches to the input. Rust creates scorer-level lookups for no-score paths. Its simple convenience overload supplies true cacheability and no skip. The configurable overload drops cost metadata after lookup.

Java wrapper creation is linear in existing wrapping depth. Rust callers must select the appropriate cacheability gate. Detailed positional matches still need the original clauses.

**Compared paths** · QueryCache.java:34, LRUQueryCache.java:498–505,767–777, exec/cache.rs:653–690, exec/build.rs:1385–1425

**Commits** · `2f9c6853d`, `7995cf37d`

- QueryCache.java L34 (`java/core/src/java/org/apache/lucene/search/QueryCache.java#L34`) · M21091
- LRUQueryCache.java L498 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L498`) · M20443, M20471, M20472
- cache.rs L653 (`crates/lucene-search/src/exec/cache.rs#L653`) · M74404, M74405

<a id="cache-cache_lookup"></a>
## Cache lookup

Java first checks leaf identity and canonicalizes the query, then uses per-leaf identity lookups with put-if-absent and removal. Entry-size and leaf gates precede tryLock. Rust synchronizes segment lookups and recovers the inner value of a poisoned lock. Builders run outside the mutex. Expected constant lookup after key formation.

Concurrency can change lock waits and replacement order. A duplicate build need not produce an additional retained entry. See S38 for construction before charging.

**Compared paths** · LRUQueryCache.java:293–315,709–751,791–833, exec/cache.rs:408–410,763–812,935–977

**Commits** · `2f9c6853d`, `67c1ee8b7`

- LRUQueryCache.java L293 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L293`) · M20433, M20464, M20468, M20469, M20474
- cache.rs L408 (`crates/lucene-search/src/exec/cache.rs#L408`) · M74380

<a id="cache-cache_populate_bits"></a>
## Cache populate bits

Java populates through a bulk scorer with no deletion mask. It ignores scorer assignment, supports single IDs, ranges and streams via a lazy 128-int buffer, and counts insertions. Rust can reuse a constant set or materialize from exact iteration. Bit storage scales with maxDoc divided by eight.

Assumes unique emitted docs. Cost estimates choose the initial shape. A Java customization can decline population.

**Compared paths** · LRUQueryCache.java:526–596, exec/cache.rs:1009–1077

**Commits** · `2f9c6853d`, `5ccf4761a`

- LRUQueryCache.java L545 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L545`) · M20447, M20448, M20449, M20450, M20451, M20452

<a id="cache-cache_populate_sparse"></a>
## Cache populate sparse

Java streams IDs and ranges into a Roaring builder without score access. Rust segment collection appends sparse sorted i32 IDs and can promote to bits at one percent. Standalone Rust uses a separate Roaring conversion. The retained segment vector scales with match count.

Java uses estimated cost. Rust segment collection can revisit the final representation after actual cardinality. See CACHE01 for the standalone path.

**Compared paths** · LRUQueryCache.java:598–627, exec/cache.rs:1009–1077, docid_set.rs:860–871

**Commits** · `2f9c6853d`, `eb76a889c`

- LRUQueryCache.java L598 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L598`) · M20453, M20454, M20455, M20456, M20457

<a id="cache-cache_count"></a>
## Cache count

Java stores count alongside a DocIdSet, checks deletions first and falls back to input count on miss. Rust cardinality and emptiness read stored counters or vector lengths. Live counts intersect bit words or test sparse IDs. Without masks the cached count is O(1).

Rust whole-query admission can populate. A Java delegated count can itself use shortcuts. Compare masked and unmasked work separately.

**Compared paths** · LRUQueryCache.java:887–933,950–966, exec/cache.rs:81–111, lib.rs:2370–2398

**Commits** · `dbb3e19d3`, `2f9c6853d`

- LRUQueryCache.java L887 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L887`) · M20478, M20480, M20481, M20482, M20483
- cache.rs L81 (`crates/lucene-search/src/exec/cache.rs#L81`) · M74364, M74366

<a id="cache-cache_entry_charges"></a>
## Cache entry charges

Java separately charges query keys, map slots and per-leaf DocIdSets under the write lock, decrementing on eviction or resetting on clear. Rust charges key bytes, set words or vector capacity and an overhead allowance. Dropping Inner subtracts its retained balance. O(1) accounting for ordinary sets.

Charges are estimates. They do not include all retained thread-local or in-flight memory. Java Accountable query computation can have its own cost.

**Compared paths** · LRUQueryCache.java:229–280,428–433,507–510,715–756, exec/cache.rs:113–138,163–165

**Commits** · `67c1ee8b7`, `c3a675c0d`

- LRUQueryCache.java L229 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L229`) · M20427, M20428, M20429, M20430, M20431, M20440, M20444, M20465, M20466, M20470
- cache.rs L113 (`crates/lucene-search/src/exec/cache.rs#L113`) · M74367, M74368, M74370

<a id="cache-cache_eviction_order"></a>
## Cache eviction order

Rust stores an atomic node budget and statistics. Changing the limit triggers pressure checks. Finding each segment's oldest timestamp scans its map. A heap then orders candidate segments. Java evicts a canonical query across leaves. Idle budget checks are constant time.

Global statistics are separate relaxed loads. See R03 for how the units of eviction differ.

**Compared paths** · LRUQueryCache.java:346–369,406–411, exec/cache.rs:171–197,253–296

**Commits** · `77f7a8545`, `67c1ee8b7`

- cache.rs L195 (`crates/lucene-search/src/exec/cache.rs#L195`) · M74372, M74375, M74376

<a id="cache-cache_observation"></a>
## Cache observation

Java hit and miss callbacks update adders and aggregate them for totals. Rust standalone counters and length read directly. Java eviction count derives from lifetime insertions less current entries. Rust increments its explicit counter when removing the least-recent entry under pressure.

Manual clear and removal have different accounting semantics. These public standalone counters do not describe the native segment cache. Java LongAdder sums may visit stripes.

**Compared paths** · LRUQueryCache.java:207–220,639–700, query_cache.rs:173–204,333–341

**Commits** · `243baf4b8`, `eb76a889c`

- LRUQueryCache.java L207 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L207`) · M20425, M20426, M20458, M20459, M20460, M20461, M20462, M20463
- query_cache.rs L173 (`crates/lucene-search/src/query_cache.rs#L173`) · M79226, M79227, M79228, M79229, M79230, M79231, M79232

<a id="cache-cache_inspection"></a>
## Cache inspection

Java diagnostic checks reconstruct key membership, RAM and counts under lock. Query snapshots copy the LRU list and resources expose leaves. Rust test-only helpers inject sets at cost zero, bind a custom node and return locked entry counts and charged bytes.

Java verification traverses entries and leaf structures. Rust stats are O(1) reads under a mutex. Inspection only, no tests executed.

**Compared paths** · LRUQueryCache.java:436–496,512–520, exec/cache.rs:931–933,983–992

**Commits** · `2f9c6853d`, `77f7a8545`

- LRUQueryCache.java L436 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L436`) · M20441, M20442, M20445
- cache.rs L931 (`crates/lucene-search/src/exec/cache.rs#L931`) · M74413, M74415, M74416

<a id="cache-cache_standalone_lru"></a>
## Cache standalone lru

An optional RAM limit accompanies entry count. Rust standalone lookup bumps a monotonic stamp, shares the returned set, and keeps a hash map and BTree ordered by stamp in sync. Failed computation exits before insertion. Insert then evict until both limits hold. Each ordered index change is logarithmic.

Standalone limits charge sets and count segment-query pairs. The configured Java map bounds canonical queries. A zero entry limit still invokes computation.

**Compared paths** · LRUQueryCache.java:120–146,283–289,317–369, query_cache.rs:148–170,217–240,304–341

**Commits** · `243baf4b8`, `eb76a889c`

- query_cache.rs L148 (`crates/lucene-search/src/query_cache.rs#L148`) · M79224, M79225, M79233, M79235, M79236, M79237

<a id="cache-cache_explicit_removal"></a>
## Cache explicit removal

Java clearQuery removes the canonical query and visits leaf caches. Rust remove targets one cloned segment-query pair, updates the ordered index and subtracts the stored charge. Clear resets storage and RAM totals while preserving historical counters.

Single Rust removal requires key cloning and a logarithmic index update. Java query-wide removal scales with leaves. See R08 for segment lifecycle.

**Compared paths** · LRUQueryCache.java:394–426, query_cache.rs:351–389

**Commits** · `243baf4b8`, `eb76a889c`

- LRUQueryCache.java L394 (`java/core/src/java/org/apache/lucene/search/LRUQueryCache.java#L394`) · M20437, M20439
- query_cache.rs L365 (`crates/lucene-search/src/query_cache.rs#L365`) · M79239, M79240, M79241

<a id="cache-cache_cursor"></a>
## Cache cursor

The cached cursor starts at minus one. Dense traversal seeks the next set bit. Sparse Rust traversal increments the current index or gallops then binary searches for a target. Cost defaults to cardinality and can be replaced by a builder estimate.

Forward-only advances are assumed. Dense work follows skipped words. Sparse advances scale logarithmically with the skipped IDs.

**Compared paths** · LRUQueryCache.java:950–961, util/BitSetIterator.java:66–103, exec/cache.rs:1103–1188

**Commits** · `2f9c6853d`, `ed0f96664`

- cache.rs L1103 (`crates/lucene-search/src/exec/cache.rs#L1103`) · M74418, M74419, M74420, M74421, M74422, M74423, M74424

<a id="cache-cache_constant_score"></a>
## Cache constant score

Constant score and maximum are identical. Only a strict minimum above the constant in top scores exhausts future iteration. Java swaps delegates. Rust sets an exhausted flag. O(1) per update.

Threshold ties remain eligible. Caller publication and total-hit semantics are separate.

**Compared paths** · ConstantScoreScorer.java:144–153, exec/cache.rs:1190–1204

**Commits** · `2f9c6853d`

- cache.rs L1190 (`crates/lucene-search/src/exec/cache.rs#L1190`) · M74425, M74426, M74427

<a id="cache-cache_membership"></a>
## Cache membership

Rust exposes a shared dense set and O(1) membership probes. The cheap exact probe moves only on a hit. For zero-score filter windows it copies aligned words, masks endpoint bits and advances to the exclusive end. Java can OR a range into a destination.

Rust expects a cleared destination and configured window length. Sparse sets and exhausted cursors decline these direct probes. Copy cost follows covered words.

**Compared paths** · util/BitSetIterator.java:123–135, ConjunctionDISI.java:116–135, exec/cache.rs:1206–1270

**Commits** · `eafce08e1`, `2f9c6853d`

- cache.rs L1206 (`crates/lucene-search/src/exec/cache.rs#L1206`) · M74428, M74429, M74430, M74431

<a id="cache-cache_run_end"></a>
## Cache run end

Both remember the known run and extend from its end, capping lookahead at 65536 bits. Sequential calls avoid repeatedly scanning an entire long run. Sparse Rust cursors report a single-document prefix.

A returned boundary can be a prefix. Dense cost follows newly inspected words. Requires immutable membership while iterating.

**Compared paths** · util/BitSetIterator.java:106–120, exec/cache.rs:1277–1303

**Commits** · `44f1daa17`

- cache.rs L1277 (`crates/lucene-search/src/exec/cache.rs#L1277`) · M74432

<a id="cache-cache_bit_pool"></a>
## Cache bit pool

The Rust dense-set destructor offers storage to a thread-local deque. It counts logical words, drops oversize sets and evicts oldest first above 32 sets or 8 MiB. Take searches newest-first for exact length and clears only on reuse. Java allocates the bitset on build.

Bounded deque scans, linear clearing in words. Logical byte limit is per thread. Allocator capacity and actual residency can differ.

**Compared paths** · LRUQueryCache.java:556–558, exec/cache.rs:71–75, bit_set_pool.rs:53–95

**Commits** · `cc90801a9`, `875a0dcff`, `496043135`

- cache.rs L71 (`crates/lucene-search/src/exec/cache.rs#L71`) · M74363
- bit_set_pool.rs L53 (`crates/lucene-search/src/bit_set_pool.rs#L53`) · M72320, M72321, M72322

<a id="cache-cache_bit_pool_fixtures"></a>
## Cache bit pool fixtures

Test-only helpers recount exact-size spares and compare tracked bytes with a sum. Source fixtures exercise the count ceiling, zeroing on take and FIFO eviction of sets just over half the byte allowance.

Rust-only reuse checks read statically. No allocator or thread scheduling tests ran.

**Compared paths** · LRUQueryCache.java:556–558, bit_set_pool.rs:99–149

**Commits** · `875a0dcff`, `496043135`

- bit_set_pool.rs L99 (`crates/lucene-search/src/bit_set_pool.rs#L99`) · M72323, M72324, M72325, M72326

<a id="cache-cache_column_storage"></a>
## Cache column storage

Rust ordinals are O(1) probes for ordinal or term columns. Payload estimates sum vector lengths or point-block capacity by representation. A separate process total is capped at 512 MiB or one eighth of a smaller applicable process bound. Column drop subtracts the segment balance.

These are auxiliary sort, group, point and join columns. The Java comparator reads DocValues on demand. Column payload estimates exclude some spare capacity.

**Compared paths** · comparators/LongComparator.java:80–104, exec/cache.rs:353–394,424–443, top_field.rs:2903–2970

**Commits** · `bbdb8ce56`, `e06475fd6`, `2776af8a5`, `4defc30d8`

- cache.rs L353 (`crates/lucene-search/src/exec/cache.rs#L353`) · M74378, M74379, M74381, M74382, M74383

<a id="cache-cache_column_publication"></a>
## Cache column publication

Rust stores ordinary columns on exactly the second use in eligible leaves. An optional footprint hint can skip a builder. The final reservation uses an atomic update. Terms columns instead build on first use and recheck publication under lock. Java field comparison has no identical publication stage.

Build work depends on the concrete column. Ordinary overflow can return an uncached value. Terms rejection remembers the key. Admission and construction have distinct lifetimes.

**Compared paths** · comparators/LongComparator.java:80–104, exec/cache.rs:819–928, top_field.rs:2903–2970,3504–3595

**Commits** · `bbdb8ce56`, `ca55cfc37`, `2776af8a5`, `35fed5e71`, `4defc30d8`

- cache.rs L819 (`crates/lucene-search/src/exec/cache.rs#L819`) · M74410, M74411, M74412

<a id="cache-cache_column_fixtures"></a>
## Cache column fixtures

Rust fixture assertions cover one-off join keys capped at 256 tracked names and preflight rejection of a known oversize point bitmap even after reuse. Loops cover 512 names and three attempts respectively.

Source read only. The tested preflight supplies a nonzero estimate. No empirical memory conclusion.

**Compared paths** · comparators/LongComparator.java:80–104, exec/cache.rs:1310–1343

**Commits** · `35fed5e71`, `4defc30d8`

- cache.rs L1310 (`crates/lucene-search/src/exec/cache.rs#L1310`) · M74433, M74434

