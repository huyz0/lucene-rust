# Profiling and assertions

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="profile-profile_clock"></a>
## Profile clock

Java accepts an empty or seeded timer and reads System.nanoTime. Rust initializes timers by default and uses process-relative Instant elapsed nanoseconds plus one, with a shared epoch. Both use constant state and reserve zero as idle.

Compare elapsed intervals only. The clocks have independent origins.

**Compared paths** · QueryProfilerTimer.java:39–55, exec/profile.rs:62–83

**Commits** · `24f584a52`

- profile.rs L62 (`crates/lucene-search/src/exec/profile.rs#L62`) · M75107, M75108
- QueryProfilerTimer.java L39 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerTimer.java#L39`) · M36808, M36809, M36810

<a id="profile-profile_sample"></a>
## Profile sample

Both count every call and sample after a gap based on last sampled count shifted right eight, capped at 1024 skipped calls. They weight a sampled interval of at least 1 ns by calls since the last sample and extrapolate the tail with integer arithmetic. Rust test source checks clock order and counts after 300 and 5300 calls.

This estimates time in constant state. Java accessors reject a running timer, Rust accessors expose stored fields. Test source gives no timing measurements.

**Compared paths** · QueryProfilerTimer.java:58–119, exec/profile.rs:86–125,502–525

**Commits** · `24f584a52`

- profile.rs L99 (`crates/lucene-search/src/exec/profile.rs#L99`) · M75110, M75111, M75112, M75113, M75152, M75153
- QueryProfilerTimer.java L58 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerTimer.java#L58`) · M36811, M36812, M36813, M36814, M36815

<a id="profile-profile_taxonomy"></a>
## Profile taxonomy

Java selects query-level CREATE_WEIGHT or leaf-level timers including COUNT and lowercases enum names with Locale.ROOT. Rust allocates eight timer slots per new segment and path pair, reuses Rc handles on repeat lookup and stores the first type name per path. Hashing and copying depend on path length.

Rust replay records scorer operations. Weight and count totals are separate concepts.

**Compared paths** · QueryProfilerTimingType.java:23–52, QueryProfilerBreakdown.java:40–57, exec/profile.rs:39–58,229–243

**Commits** · `24f584a52`

- QueryProfilerBreakdown.java L40 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerBreakdown.java#L40`) · M36773, M36774
- QueryProfilerTimingType.java L40 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerTimingType.java#L40`) · M36816, M36817, M36818
- profile.rs L229 (`crates/lucene-search/src/exec/profile.rs#L229`) · M75122

<a id="profile-profile_session"></a>
## Profile session

Java owns tree storage per searcher. Rust owns the current segment, stack, maps and order per session. Installation swaps a thread-local Rc and Drop restores the prior value. Test source checks nested identity and removal. Installation has constant overhead.

One Rust session is thread-local while installed. Nesting checks use lexical guard order.

**Compared paths** · QueryProfilerIndexSearcher.java:36–39, QueryProfilerTree.java:56–62, exec/profile.rs:202–209,246–277,560–575

**Commits** · `24f584a52`

- profile.rs L202 (`crates/lucene-search/src/exec/profile.rs#L202`) · M75119, M75120, M75123, M75124, M75125, M75126, M75156
- QueryProfilerIndexSearcher.java L36 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerIndexSearcher.java#L36`) · M36778
- QueryProfilerTree.java L56 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerTree.java#L56`) · M36819

<a id="profile-profile_labels"></a>
## Profile labels

Java derives query class name with an anonymous superclass fallback and calls query.toString for description. Rust extracts the initial alphanumeric and underscore prefix of Debug formatting and stops on the first delimiter. The term helper also exercises Boost and ConstantScore names.

Rust work follows the variant name for the tested forms. No description or Java class-name equivalence is implied.

**Compared paths** · QueryProfilerBreakdown.java:91–102, exec/profile.rs:138–156,493–499,528–534

**Commits** · `24f584a52`

- profile.rs L138 (`crates/lucene-search/src/exec/profile.rs#L138`) · M75114, M75115, M75151, M75154
- QueryProfilerBreakdown.java L91 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerBreakdown.java#L91`) · M36776, M36777

<a id="profile-profile_tree_links"></a>
## Profile tree links

Java assigns integer tokens and links a new node to the top of a stack or roots. Rust identifies descendants by in-memory address and stores relative child index vectors per frame. One traversal copies the sum of relative path lengths. Boolean ordering is must, filter, should, must-not. Dismax uses vector order. The test inspects four paths under Boost.

Path recovery requires recognized parent types and stable references while building. The nested fixture covers Boost, ConstantScore and DisjunctionMax.

**Compared paths** · QueryProfilerTree.java:75–130,187–192, exec/profile.rs:158–175,282–296,320–335,537–557

**Commits** · `24f584a52`

- profile.rs L158 (`crates/lucene-search/src/exec/profile.rs#L158`) · M75116, M75117, M75118, M75127, M75129, M75155
- QueryProfilerTree.java L75 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerTree.java#L75`) · M36820, M36821, M36822, M36826

<a id="profile-profile_build"></a>
## Profile build

Java times query weight creation with stack cleanup in finally, then times obtaining a supplier, constructing a scorer and reading supplier cost. Top-level notification delegates. Rust enters by path, times build, pops even on a returned Err, and wraps present scorers. A direct child receives a separately started and stopped build timer after lookup.

Child work contributes to enclosing builds. Timer counts need not correspond to Java supplier calls. Rust panic unwinding is distinct from returning Err.

**Compared paths** · QueryProfilerIndexSearcher.java:51–67, QueryProfilerTree.java:133–135, QueryProfilerWeight.java:36–39,52–75,89–102, exec/profile.rs:300–366, exec/build.rs:156–170

**Commits** · `24f584a52`

- QueryProfilerIndexSearcher.java L51 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerIndexSearcher.java#L51`) · M36780
- QueryProfilerTree.java L133 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerTree.java#L133`) · M36823
- QueryProfilerWeight.java L36 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerWeight.java#L36`) · M36830, M36833, M36835, M36836
- profile.rs L300 (`crates/lucene-search/src/exec/profile.rs#L300`) · M75128, M75130

<a id="profile-profile_rewrite"></a>
## Profile rewrite

Java stores a scratch start and accumulates at least one nanosecond per rewrite with constant timer state. Rust profile_query rewrites point ranges and obtains statistics before installing the scorer session.

Restrict the comparison to native scorer replay. Host-side rewrite reporting is outside these entry points.

**Compared paths** · QueryProfilerIndexSearcher.java:41–49,72–74, QueryProfilerTree.java:195–216, profile_search.rs:69–99

**Commits** · `24f584a52`

- QueryProfilerIndexSearcher.java L72 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerIndexSearcher.java#L72`) · M36781
- QueryProfilerTree.java L195 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerTree.java#L195`) · M36827, M36828, M36829

<a id="profile-profile_result_tree"></a>
## Profile result tree

Java recursively visits child tokens, combines query and thread timings and computes earliest start and total. Rust iterates first-build order and copies path, kind and timers into one report per segment and path. Report work follows emitted nodes and copied path or description data.

Tree totals include nested timings. Flat native reports retain segment identity and require a separate aggregation for Java-style output.

**Compared paths** · QueryProfilerBreakdown.java:60–89, QueryProfilerIndexSearcher.java:79–81, QueryProfilerTree.java:143–180, exec/profile.rs:212–227

**Commits** · `24f584a52`

- QueryProfilerBreakdown.java L60 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerBreakdown.java#L60`) · M36775
- QueryProfilerIndexSearcher.java L79 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerIndexSearcher.java#L79`) · M36782
- QueryProfilerTree.java L143 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerTree.java#L143`) · M36824, M36825
- profile.rs L212 (`crates/lucene-search/src/exec/profile.rs#L212`) · M75121

<a id="profile-profile_result_views"></a>
## Profile result views

Java requires both breakdown collections, defaults null children to an empty list and returns scalar fields or unmodifiable views in constant work. Rust reports carry owned paths, kind strings and timer arrays. Profiled returns the nodes alongside collected hits and total.

Java views reference supplied collections. Rust snapshots copy timers when the report is created.

**Compared paths** · QueryProfilerResult.java:42–98, exec/profile.rs:188–199,212–227, profile_search.rs:37–45

**Commits** · `24f584a52`

- QueryProfilerResult.java L42 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerResult.java#L42`) · M36783, M36784, M36785, M36786, M36787, M36788, M36789, M36790

<a id="profile-profile_scorer_identity"></a>
## Profile scorer identity

Java binds seven operation timers and delegates docID and child inspection. Rust shares an array of timers with the session and uses a generic timed closure. Document, cost, run boundaries and Indri or smoothing helpers directly delegate. Each adds constant wrapper work apart from inner operations.

Rust tracks child identity during construction. A returned Result ends the timed call, while an unwind skips its ordinary stop.

**Compared paths** · QueryProfilerScorer.java:42–57,69–72, exec/profile.rs:372–390,400–402,442–456

**Commits** · `24f584a52`

- QueryProfilerScorer.java L42 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerScorer.java#L42`) · M36791, M36792, M36794
- profile.rs L379 (`crates/lucene-search/src/exec/profile.rs#L379`) · M75131, M75132, M75135, M75144, M75145, M75146, M75147

<a id="profile-profile_iterators"></a>
## Profile iterators

Java wraps both iterator and approximation, sharing advance and next timers and adding matches timing when a two-phase iterator exists. Rust combines cursor roles, times movement and only times matches on two-phase scorers. Both pass through match cost. Per call accounting is constant.

A candidate and a confirmed match have different meanings. Match counts need not equal movement counts.

**Compared paths** · QueryProfilerScorer.java:74–157, exec/profile.rs:392–418

**Commits** · `24f584a52`

- QueryProfilerScorer.java L74 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerScorer.java#L74`) · M36795, M36796, M36797, M36798, M36799, M36800, M36801, M36802, M36803, M36804
- profile.rs L392 (`crates/lucene-search/src/exec/profile.rs#L392`) · M75133, M75134, M75136, M75137, M75138

<a id="profile-profile_scoring"></a>
## Profile scoring

Score, shallow advance, max bound and minimum competitive score each have separate timers surrounding a single delegate call. Rust passes through the unbounded hint directly. Java uses finally on exceptional paths.

Timing the bounds does not change their values. Counts reflect actual calls on the wrapped execution route.

**Compared paths** · QueryProfilerScorer.java:59–67,159–187, exec/profile.rs:420–440

**Commits** · `24f584a52`

- QueryProfilerScorer.java L59 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerScorer.java#L59`) · M36793, M36805, M36806, M36807
- profile.rs L420 (`crates/lucene-search/src/exec/profile.rs#L420`) · M75139, M75140, M75141, M75142, M75143

<a id="profile-profile_default_bulk"></a>
## Profile default bulk

Java times weight count, disables weight cacheability and uses the default supplier bulk scorer. Rust replay uses the generic per-document batch loop to include movement and score timers and suppresses selected fusions while active. Test source checks absent sessions and records one root build even with no scorer.

The native matching collector can count by traversal. Replay may use existing segment resources. The test checks the shortcut gate and report shape only.

**Compared paths** · QueryProfilerWeight.java:41–50,77–87,106–109, exec/profile.rs:458–485,578–602, exec/mod.rs:298–324, profile_search.rs:99–157

**Commits** · `24f584a52`

- QueryProfilerWeight.java L41 (`java/sandbox/src/java/org/apache/lucene/sandbox/search/QueryProfilerWeight.java#L41`) · M36831, M36834, M36837
- profile.rs L458 (`crates/lucene-search/src/exec/profile.rs#L458`) · M75148, M75149, M75157, M75158

<a id="profile-filter_weight_dispatch"></a>
## Filter weight dispatch

Java retains the wrapped weight with its own or a supplied query and directly forwards cacheability, explanation, matches, supplier and count. Rust selects functions by clause. The test wrapper delegates explain and matches to the inner query, while scorer instrumentation wraps build output. Count shortcuts use optional values.

The Rust dispatch cost depends on the clause and wrapper depth. There is no common Weight object here. Subclass-specific count and cache overrides require separate review.

**Compared paths** · FilterWeight.java:33–70, exec/build.rs:156–171, explain.rs:605–622, matches.rs:1108–1110, segment_cacheable.rs:54–65, weight_count.rs:7–28

**Commits** · `4c1acbcf1`, `df9e0dfe5`, `24f584a52`

- FilterWeight.java L33 (`java/core/src/java/org/apache/lucene/search/FilterWeight.java#L33`) · M20105, M20106, M20107, M20108, M20109, M20110, M20111

<a id="profile-filter_collector_dispatch"></a>
## Filter collector dispatch

Java delegates leaf lookup, weight, score mode, scorer installation, scalar collection and finish, decorating the wrapped name for diagnostics. Java inherited batches decompose through scalar collection. Rust mutable borrows forward collection and threshold hints. LeafCollector shifts local IDs by doc base and can pass ranges and arrays through directly.

Rust trait defaults decline a batch or loop over a range. This API has no matching setWeight, setScorer or finish callback. A custom wrapper can alter delegation.

**Compared paths** · FilterCollector.java:32–54, FilterLeafCollector.java:22–64, collectors.rs:36–75, collector.rs:210–230,251–310

**Commits** · `7867edc49`, `c0ac74bf5`

- FilterCollector.java L32 (`java/core/src/java/org/apache/lucene/search/FilterCollector.java#L32`) · M20073, M20074, M20075, M20076, M20077
- FilterLeafCollector.java L37 (`java/core/src/java/org/apache/lucene/search/FilterLeafCollector.java#L37`) · M20083, M20084, M20085, M20086, M20087

<a id="profile-score_cache_scope"></a>
## Score cache scope

Java wraps a leaf once, installs a lazy score cache on each scorer change and invalidates before collecting a document. It forwards competitive iteration and score thresholds and exposes a CACHED child. Rust MultiCollector shares the supplied score by value across children. Field sorting caches the first requested score by local document. Storage is constant per active cache.

Java can avoid computing an unrequested score. Rust push and lazy field-sort routes have different points of evaluation. No cross-document score reuse is intended.

**Compared paths** · ScoreCachingWrappingScorer.java:42–101, collectors.rs:8–25,138–192, top_field.rs:3978–3985,4058–4072

**Commits** · `c0ac74bf5`, `1ee67dcd9`

- ScoreCachingWrappingScorer.java L42 (`java/core/src/java/org/apache/lucene/search/ScoreCachingWrappingScorer.java#L42`) · M21199, M21200, M21201, M21202, M21203, M21204, M21205, M21206, M21207

<a id="profile-assert_install"></a>
## Assert install

Java holds a seeded random per searcher and normally chooses the supplied bulk scorer. Rust swaps thread-local JavaRandom state and restores it on guard drop. Without a guard the own bulk path is selected. With a guard a draw below 99 of 100 selects it. Test source exercises nesting and bounds the fallback count over 2000 draws.

Rust uses the default rarity multiplier. State is thread-local and only compiled in tests or with asserting enabled. Draw streams depend on call order.

**Compared paths** · AssertingIndexSearcher.java:37–61, AssertingWeight.java:81–99, exec/asserting.rs:28–76, exec/asserting/tests.rs:84–106,137–141

**Commits** · `4c1acbcf1`, `df9e0dfe5`

- asserting.rs L41 (`crates/lucene-search/src/exec/asserting.rs#L41`) · M74134, M74135, M74136, M74137, M74138
- tests.rs L84 (`crates/lucene-search/src/exec/asserting/tests.rs#L84`) · M74118, M74120

<a id="profile-assert_weight"></a>
## Assert weight

Both require a count at least minus one and at most known live documents, nonnegative lead and scorer costs and top-level TopScores status for threshold setting. Rust computes live cardinality from a supplied bitset or uses maxDoc, and wraps the built scorer only under the guard. Test source exercises invalid and unknown bounds.

Live cardinality can inspect the bitset words. Missing leaf size and live mask leave only a lower count bound. Java supplier single-use state has a separate lifecycle.

**Compared paths** · AssertingWeight.java:43–50,59–79,101–113, exec/asserting.rs:80–117, exec/asserting/tests.rs:109–134, exec/build.rs:166–170

**Commits** · `4c1acbcf1`, `df9e0dfe5`

- asserting.rs L80 (`crates/lucene-search/src/exec/asserting.rs#L80`) · M74139, M74140, M74141
- tests.rs L109 (`crates/lucene-search/src/exec/asserting/tests.rs#L109`) · M74119

<a id="profile-assert_cursor"></a>
## Assert cursor

Both capture initial document, permissions and shallow target, reject movement after exhaustion, check target progress and compare reported document with inner state. Rust chooses Approximating or Iterating after a move from the inner two-phase flag, with Finished at the sentinel. Cost and two-phase capability delegate.

One state record per wrapped scorer. Java distinguishes the exact iterator from an approximation while Rust exposes a combined cursor.

**Compared paths** · AssertingScorer.java:61–86,144–196,217–258, exec/asserting.rs:143–232

**Commits** · `4c1acbcf1`

- asserting.rs L144 (`crates/lucene-search/src/exec/asserting.rs#L144`) · M74142, M74143, M74144, M74145, M74146, M74147, M74148, M74149

<a id="profile-assert_confirmation"></a>
## Assert confirmation

Both require approximation state before two-phase verification and check synchronized document IDs on success before moving to Iterating. Both reject NaN and negative match costs. The Rust fixture advances the inner cursor separately and expects a panic on confirmation.

Failure leaves approximation state. Single-phase Rust matches calls delegate immediately. The fixture is a source-level oracle.

**Compared paths** · AssertingScorer.java:259–279, exec/asserting.rs:234–262, exec/asserting/tests.rs:341–352

**Commits** · `4c1acbcf1`

- asserting.rs L234 (`crates/lucene-search/src/exec/asserting.rs#L234`) · M74150, M74151
- tests.rs L343 (`crates/lucene-search/src/exec/asserting/tests.rs#L343`) · M74122

<a id="profile-assert_score_bounds"></a>
## Assert score bounds

Both require scored and positioned iteration for score, check NaN and signed zero by total float comparison, and compare against the bound after shallow advancement. Shallow targets and competitive thresholds are nondecreasing. A max bound requires position or an earlier shallow call. Rust forwards the unbounded flag.

Assertion mode can call max score once more per scored hit after a shallow target. Minimum thresholds require top-level scoring permission.

**Compared paths** · AssertingScorer.java:88–133, exec/asserting.rs:264–338

**Commits** · `4c1acbcf1`

- asserting.rs L264 (`crates/lucene-search/src/exec/asserting.rs#L264`) · M74152, M74153, M74154, M74155, M74156

<a id="profile-assert_runs"></a>
## Assert runs

Java exact run-end checks iterator state and a strict increase. Rust checks a strict increase for document runs and permits equality on its two-phase run end. Constant bitsets, scalar constants, containment, Indri boost and smoothing use one delegate each.

Rust hint methods reflect its combined scorer API. The two-phase boundary can indicate no guaranteed run.

**Compared paths** · AssertingScorer.java:207–213,217–285, exec/asserting.rs:340–378

**Commits** · `4c1acbcf1`, `183b4e54f`

- asserting.rs L340 (`crates/lucene-search/src/exec/asserting.rs#L340`) · M74157, M74158, M74159, M74160, M74161, M74162, M74163

<a id="profile-assert_batch_cursor"></a>
## Assert batch cursor

Both require an initially positioned scored cursor, delegate the batch and synchronize changed cursor state to Finished or Iterating. Rust also delegates unscored batches, both batch preferences, constant-score status and batched confirmation support. Checking cursor state is constant work per batch.

Java states the empty-buffer boundary explicitly. Scored, unscored and exact-boundary entry points have distinct contracts.

**Compared paths** · AssertingScorer.java:288–308, exec/asserting.rs:380–436, exec/mod.rs:220–282

**Commits** · `4c1acbcf1`, `fa28d6987`, `cea55bc79`

- asserting.rs L380 (`crates/lucene-search/src/exec/asserting.rs#L380`) · M74164, M74165, M74166, M74167, M74168, M74169

<a id="profile-assert_batch_matches"></a>
## Assert batch matches

Rust checks increasing documents strictly beyond its prior cursor, delegates vector confirmation, then verifies the last cursor and sets state from the final keep bit. The fixture checks a rejected and a confirmed candidate, an empty slice, scalar bounds and scored batch exhaustion.

Ordering validation costs one scan of the input. The caller supplies matching output length. Java reference checks individual document transitions.

**Compared paths** · AssertingScorer.java:217–279, exec/asserting.rs:438–462, exec/mod.rs:276–296, exec/asserting/tests.rs:144–190

**Commits** · `4c1acbcf1`

- asserting.rs L438 (`crates/lucene-search/src/exec/asserting.rs#L438`) · M74170
- tests.rs L144 (`crates/lucene-search/src/exec/asserting/tests.rs#L144`) · M74121

<a id="profile-assert_leaf_hits"></a>
## Assert leaf hits

Both validate strict document order and half-open window membership. Rust additionally checks each supplied score, offsets batched local IDs, and advances last collected only through the prefix accepted by the delegate. A nonempty range checks both endpoints and records max minus one.

Validation is linear in zipped pairs and constant for a range. Java streams have independent exhaustion and scorer-access checks. Rust receives values directly.

**Compared paths** · AssertingLeafCollector.java:45–49,88–133,193–223, exec/asserting.rs:475–502,521–545

**Commits** · `4c1acbcf1`

- asserting.rs L475 (`crates/lucene-search/src/exec/asserting.rs#L475`) · M74171, M74172, M74173, M74180, M74181

<a id="profile-assert_leaf_hints"></a>
## Assert leaf hints

Java wraps a supplied scorer and a possible competitive iterator. Rust passes minimum score, mode, pruning threshold, hit target, losing-hit count and added-hit requests to its inner collector. Each wrapper performs constant work.

Count-only forwarding carries no document sequence to validate. The threshold direction follows the Rust push collector design.

**Compared paths** · AssertingLeafCollector.java:51–86,135–175, exec/asserting.rs:503–520, collector.rs:130–203

**Commits** · `4c1acbcf1`

- asserting.rs L503 (`crates/lucene-search/src/exec/asserting.rs#L503`) · M74174, M74175, M74176, M74177, M74178, M74179

<a id="profile-assert_bulk_window"></a>
## Assert bulk window

Both seed a bulk wrapper, reject backward or inverted outer windows and nest two asserting collectors. Each iteration chooses the remaining range or an interval bounded by 10, 100 or 5000, clamped by max. Exhaustion is required at maxDoc. Earlier returns draw inclusively between max and next.

Work grows with inner windows plus validation of hits. Rust substitutes the terminal sentinel when maxDoc is unknown, preserving the whole-leaf terminal branch.

**Compared paths** · AssertingWeight.java:81–99, AssertingBulkScorer.java:30–46,57–88, exec/asserting.rs:557–628

**Commits** · `4c1acbcf1`, `1bffda0b7`, `72afa2036`

- asserting.rs L560 (`crates/lucene-search/src/exec/asserting.rs#L560`) · M74182, M74183, M74184

<a id="profile-assert_random_range"></a>
## Assert random range

Rust supplies the inclusive RandomNumbers draw locally. Narrow ranges use a bounded int. Wide ranges mask powers of two or reject biased long draws using unsigned shift and wrapping arithmetic. Test source checks bounds, a full-range call and deterministic equal seeds.

Expected constant draws with a rejection loop. The Java dependency call is visible here. Bounds checks alone do not establish identical random sequences.

**Compared paths** · AssertingBulkScorer.java:82–86, exec/asserting.rs:631–660, exec/asserting/tests.rs:519–537

**Commits** · `4c1acbcf1`

- asserting.rs L634 (`crates/lucene-search/src/exec/asserting.rs#L634`) · M74185, M74186
- tests.rs L519 (`crates/lucene-search/src/exec/asserting/tests.rs#L519`) · M74132

<a id="profile-assert_fake_cursor"></a>
## Assert fake cursor

The Rust fixture copies candidate IDs, starts at minus one and scans for the first ID at least the target or deliberately returns target minus two. Optional membership, match cost, score, bound, shallow and run-end overrides isolate individual contracts under top-level permissions.

Linear scans of tiny fixture vectors are test-only. The fixture supplies deliberately invalid states for checker coverage.

**Compared paths** · AssertingScorer.java:50–86,124–132,166–197,260–278, exec/asserting/tests.rs:23–81

**Commits** · `4c1acbcf1`

- tests.rs L23 (`crates/lucene-search/src/exec/asserting/tests.rs#L23`) · M74105, M74106, M74107, M74108, M74109, M74110, M74111, M74112, M74113, M74114, M74115, M74116, M74117

<a id="profile-assert_fixture_hits"></a>
## Assert fixture hits

The Rust fixture appends scalar or offset batched hits to a vector, then mixes scalar collection, accepted pairs, an empty batch and a range. It checks an ordered prefix and the final hit, and invokes threshold and count delegates.

Storage grows with received fixture hits. This case accepts whole batches and checks selected positions.

**Compared paths** · AssertingLeafCollector.java:88–133, exec/asserting/tests.rs:354–387

**Commits** · `4c1acbcf1`

- tests.rs L359 (`crates/lucene-search/src/exec/asserting/tests.rs#L359`) · M74123, M74124, M74125

<a id="profile-assert_fixture_windows"></a>
## Assert fixture windows

The fixture resumes at the returned bound after a split and compares all hits against every seventh ID over 3000 documents for 20 seeds with known or unknown maxDoc. Another case compares the following RNG draw for a whole-leaf call and checks terminal returns.

The cases exercise split boundaries and seed consumption on synthetic data. They do not execute a Java comparison.

**Compared paths** · AssertingBulkScorer.java:57–88, exec/asserting/tests.rs:421–485

**Commits** · `4c1acbcf1`, `1bffda0b7`

- tests.rs L423 (`crates/lucene-search/src/exec/asserting/tests.rs#L423`) · M74126, M74127, M74128

<a id="profile-assert_fixture_reject"></a>
## Assert fixture reject

Three small Rust cases expect panics for overlapping calls, a reversed single range, and a reported maxDoc of two with a match still pending at five. Each targets one outer range check.

Static inspection of expected panic paths only. These scenarios deliberately violate bulk contracts.

**Compared paths** · AssertingBulkScorer.java:60–64,82–87, exec/asserting/tests.rs:487–516

**Commits** · `4c1acbcf1`

- tests.rs L489 (`crates/lucene-search/src/exec/asserting/tests.rs#L489`) · M74129, M74130, M74131

<a id="profile-assert_fixture_timeout"></a>
## Assert fixture timeout

The fixture drives time-limited scoring with a false stop predicate, compares all hits with and without the guard and checks that guard seed state advanced. This exercises reuse of the asserting bulk wrapper across windows.

The seed check distinguishes the initial draw from a later one. No elapsed-time or cancellation claim follows.

**Compared paths** · AssertingBulkScorer.java:57–88, exec/asserting/tests.rs:540–569

**Commits** · `72afa2036`

- tests.rs L540 (`crates/lucene-search/src/exec/asserting/tests.rs#L540`) · M74133

