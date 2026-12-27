# Vector selection, reentry, similarity, child grouping and weight counts

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pfive-ivf-exact"></a>
## Ivf exact

Reuse float scratch, enumerate accepted docs via ordinal lookup or iterate live ordinals. Reverse heap of total-ordered scores and negative IDs retains lower IDs on finite ties. Sort survivors and return no seeds.

Custom IVF fallback. Java batches and guards queue updates.

**Compared paths** · vector_query.rs:2205–2287 and AbstractKnnVectorQuery.java:356–408

**Commits** · `5d9dcc496`, `0f1601a98`

- vector_query.rs L2205 (`crates/lucene-search/src/vector_query.rs#L2205`) · M82677, M82678, M82679

<a id="pfive-direct"></a>
## Direct

Float and byte entry points share single-leaf dispatch. Zero visit limit denotes unlimited budget.

Direct interface supplies its own segment.

**Compared paths** · vector_query.rs:2297–2321, vector_query/direct.rs:29–49 and AbstractKnnVectorQuery.java:242–297

**Commits** · `eb76a889c`

- vector_query.rs L2297 (`crates/lucene-search/src/vector_query.rs#L2297`) · M82680, M82681, M82682

<a id="pfive-multi"></a>
## Multi

Both encodings select a common multi-leaf engine. Concurrent variants change scheduling while retaining indexed order.

Rayon versus Java task executor.

**Compared paths** · vector_query.rs:2363–2409 and AbstractKnnVectorQuery.java:105–118

**Commits** · `eb76a889c`

- vector_query.rs L2363 (`crates/lucene-search/src/vector_query.rs#L2363`) · M82683, M82684, M82685, M82686

<a id="pfive-planning"></a>
## Planning

Resolve fields, compute maxDoc proportions and optimistic widths, widen collector to exploration floor and forward visit and filter options. Filtered IVF also sums live passing counts.

Custom effort and probe options. Missing fields still contribute to index maxDoc.

**Compared paths** · vector_query.rs:2413–2457 and AbstractKnnVectorQuery.java:315–343

**Commits** · `eb76a889c`, `f438956af`

- vector_query.rs L2413 (`crates/lucene-search/src/vector_query.rs#L2413`) · M82687

<a id="pfive-merge"></a>
## Merge

Collect with bases and reenter leaves whose worst retained score meets global floor including ties. Raise collector width to at least K.

Second pass retains original leaf threshold for fallback decisions.

**Compared paths** · vector_query.rs:2474–2526 and AbstractKnnVectorQuery.java:117–148,429–469

**Commits** · `eb76a889c`

- vector_query.rs L2474 (`crates/lucene-search/src/vector_query.rs#L2474`) · M82689, M82690, M82691

<a id="pfive-passes"></a>
## Passes

Keep per-leaf scores and ordinals, merge, skip reentry on early exit, empty output or single segment. Replace revisited results then merge and check liveness.

Storage scales with retained hits across leaves.

**Compared paths** · vector_query.rs:2528–2614 and AbstractKnnVectorQuery.java:105–149

**Commits** · `eb76a889c`, `0f0aa1e0c`

- vector_query.rs L2528 (`crates/lucene-search/src/vector_query.rs#L2528`) · M82692, M82693

<a id="pfive-live"></a>
## Live

Reverse lookup chooses last eligible base and accepts when no mask is present.

Ordered bases assumed. See EX132.

**Compared paths** · vector_query.rs:2617–2627 and AbstractKnnVectorQuery.java:227–253

**Commits** · `0f0aa1e0c`

- vector_query.rs L2617 (`crates/lucene-search/src/vector_query.rs#L2617`) · M82694

<a id="pfive-schedule"></a>
## Schedule

Empty seeds become absent. Load parent bits and field per selected ordinal, returning no hits for absent fields. Serial and indexed parallel branches preserve order.

Internal seeds and plans require segment-aligned arrays.

**Compared paths** · vector_query.rs:2639–2689 and AbstractKnnVectorQuery.java:105–118,429–469

**Commits** · `eb76a889c`, `412267c52`

- vector_query.rs L2639 (`crates/lucene-search/src/vector_query.rs#L2639`) · M82695, M82696

<a id="pfive-clause"></a>
## Clause

Empty hits rewrite to no docs. Otherwise materialize global ID and score pairs with bases and bind reader contexts.

Separate construction costs.

**Compared paths** · vector_query.rs:2698–2709 and AbstractKnnVectorQuery.java:149–153, DocAndScoreQuery.java

**Commits** · `e795e7001`

- vector_query.rs L2698 (`crates/lucene-search/src/vector_query.rs#L2698`) · M82697

<a id="pfive-deadline"></a>
## Deadline

Float and byte serial wrappers install an absolute deadline through extras.

Lower-level collector or exact loop must enforce it.

**Compared paths** · vector_query.rs:2713–2737 and AbstractKnnVectorQuery.java:105–118,375–381

**Commits** · `e795e7001`

- vector_query.rs L2713 (`crates/lucene-search/src/vector_query.rs#L2713`) · M82698, M82699

<a id="pfive-patience"></a>
## Patience

Store explicit threshold and patience or default to 0.995 and max of seven and truncated 30 percent of K. Both wrappers pass settings through extras.

Compared on Java-representable positive K.

**Compared paths** · vector_query.rs:2752–2807 and PatienceKnnVectorQuery.java:41–96,125–176

**Commits** · `e795e7001`

- vector_query.rs L2752 (`crates/lucene-search/src/vector_query.rs#L2752`) · M82700, M82701, M82702, M82703, M82704, M82705

<a id="pfive-seeded"></a>
## Seeded

Map seed doc lists to ordinals for float and byte phase one then use ordinary dispatch.

Seed selection precedes traversal.

**Compared paths** · vector_query.rs:2813–2845 and SeededKnnVectorQuery.java:149–169

**Commits** · `e795e7001`

- vector_query.rs L2813 (`crates/lucene-search/src/vector_query.rs#L2813`) · M82706, M82707

<a id="pfive-prefilter"></a>
## Prefilter

Build function statistics and materialize one match bitset per leaf. Java rewrites against the searcher.

See EX264 and EX91.

**Compared paths** · vector_query.rs:2850–2862 and AbstractKnnVectorQuery.java:78–103

**Commits** · `e795e7001`

- vector_query.rs L2850 (`crates/lucene-search/src/vector_query.rs#L2850`) · M82708

<a id="pfive-seed-collect"></a>
## Seed collect

Collect scored seeds, apply live and optional filters, order IDs for vector existence, then sort by score and ID before truncation.

EX126 covers staging. Java pushes filters into seed weight.

**Compared paths** · vector_query.rs:2869–2920 and SeededKnnVectorQuery.java:136–157

**Commits** · `e795e7001`

- vector_query.rs L2869 (`crates/lucene-search/src/vector_query.rs#L2869`) · M82709, M82710

<a id="pfive-thresholds"></a>
## Thresholds

Reject NaN result and decay outside zero through one including NaN. Explicit compatibility path starts at decay zero and rejects traversal greater than result.

Explicit threshold predates decay interface. Target validation separate.

**Compared paths** · vector_query.rs:2956–2998 and AbstractVectorSimilarityQuery.java:95–111

**Commits** · `aca8c648f`, `e795e7001`

- vector_query.rs L2956 (`crates/lucene-search/src/vector_query.rs#L2956`) · M82711, M82712

<a id="pfive-similarity-api"></a>
## Similarity api

Dispatch by encoding, gather hits, recheck live docs and add bases. Pass accumulated hits to bound query helper.

Hit vectors gathered in segment order.

**Compared paths** · vector_query.rs:3004–3089 and AbstractVectorSimilarityQuery.java:149–248

**Commits** · `e795e7001`, `0f0aa1e0c`

- vector_query.rs L3004 (`crates/lucene-search/src/vector_query.rs#L3004`) · M82713, M82714, M82715, M82716, M82717, M82718

<a id="pfive-similarity-leaf"></a>
## Similarity leaf

Resolve field and encoding, stop on cancellation or empty filter. Count matches by words for compatible masks or doc probes otherwise. Build ordinal adapters and choose scorer.

Quantized float dispatch depends on graph variant. See EX102.

**Compared paths** · vector_query.rs:3092–3179 and AbstractVectorSimilarityQuery.java:190–248

**Commits** · `e795e7001`, `0f0aa1e0c`, `774c47c43`

- vector_query.rs L3092 (`crates/lucene-search/src/vector_query.rs#L3092`) · M82719

<a id="pfive-similarity-run"></a>
## Similarity run

Quality one selects exact. Otherwise budget by accepted cardinality, choose explicit or decay collector and retry exact on filtered early exit unless stopping. Apply inclusive threshold and translate accepted ordinals.

Buffering and traversal have distinct triggers.

**Compared paths** · vector_query.rs:3196–3291 and AbstractVectorSimilarityQuery.java:190–248,344–367

**Commits** · `e795e7001`, `774c47c43`

- vector_query.rs L3196 (`crates/lucene-search/src/vector_query.rs#L3196`) · M82720, M82721

<a id="pfive-child-heap"></a>
## Child heap

Order by score then reverse child ID, maintain parent to heap index, replace existing parent on strict improvement and reject worse new entries at capacity.

Initial allocation capped at 2^20 slots. Within-parent ties retain first encountered.

**Compared paths** · vector_query.rs:3312–3391 and DiversifyingNearestChildrenKnnCollector.java:113–213

**Commits** · `412267c52`

- vector_query.rs L3312 (`crates/lucene-search/src/vector_query.rs#L3312`) · M82722, M82723, M82724, M82725, M82726, M82727

<a id="pfive-child-maintenance"></a>
## Child maintenance

Bubble up and down updating moved parent indices. Skip cache updates during destructive drain.

Drained heap cannot be reused. Depth grows logarithmically.

**Compared paths** · vector_query.rs:3393–3440 and DiversifyingNearestChildrenKnnCollector.java:215–310

**Commits** · `412267c52`

- vector_query.rs L3393 (`crates/lucene-search/src/vector_query.rs#L3393`) · M82728, M82729, M82730

<a id="pfive-child-collector"></a>
## Child collector

Create heap and visit counters, propagate deferred mapping errors, trim and fill winners backwards from weakest.

Top-doc extraction consumes collector.

**Compared paths** · vector_query.rs:3457–3490 and DiversifyingNearestChildrenKnnCollector.java:58–109

**Commits** · `412267c52`

- vector_query.rs L3457 (`crates/lucene-search/src/vector_query.rs#L3457`) · M82731, M82732

<a id="pfive-child-visits"></a>
## Child visits

Expose K, visit count and limit. Saturating increments and greater-or-equal termination.

Extreme overflow differs from signed arithmetic.

**Compared paths** · vector_query.rs:3494–3508 and AbstractKnnCollector.java

**Commits** · `412267c52`

- vector_query.rs L3494 (`crates/lucene-search/src/vector_query.rs#L3494`) · M82733, M82734, M82735, M82736, M82737

<a id="pfive-child-offer"></a>
## Child offer

Translate ordinal, defer first error and find next parent. Expose negative infinity until full then weakest score.

Assumes child before parent blocks.

**Compared paths** · vector_query.rs:3509–3535 and DiversifyingNearestChildrenKnnCollector.java:78–99

**Commits** · `412267c52`

- vector_query.rs L3509 (`crates/lucene-search/src/vector_query.rs#L3509`) · M82738, M82739

<a id="pfive-child-exact"></a>
## Child exact

Bound heap by cost and K, traverse accepted ordinals with optional read-ahead, emit strongest child at transitions and after final run. Remove negative sentinels.

Parent lookup frequency differs from Java.

**Compared paths** · vector_query.rs:3547–3610 and DiversifyingChildrenFloatKnnVectorQuery.java:115–152,233–253

**Commits** · `412267c52`

- vector_query.rs L3547 (`crates/lucene-search/src/vector_query.rs#L3547`) · M82740

<a id="pfive-child-order"></a>
## Child order

Comparator equality and reverse score order with higher IDs worse. Canonicalize NaNs before total comparison.

Ordering alone does not validate score inputs.

**Compared paths** · vector_query.rs:3617–3637 and DiversifyingChildrenFloatKnnVectorQuery.java:137–152, HitQueue.java

**Commits** · `412267c52`

- vector_query.rs L3617 (`crates/lucene-search/src/vector_query.rs#L3617`) · M82741, M82742, M82743, M82744

<a id="pfive-child-routing"></a>
## Child routing

No parents yields no results. Unfiltered graph uses visit limit. Filtered cost up to optimistic width goes exact, otherwise budget at most cost plus one and retry short or early searches unless timed out. Sort ordinals for reentry.

Graph translation matters on sparse fields.

**Compared paths** · vector_query.rs:3641–3748 and AbstractKnnVectorQuery.java:248–297, DiversifyingNearestChildrenKnnCollector.java:78–109

**Commits** · `412267c52`

- vector_query.rs L3641 (`crates/lucene-search/src/vector_query.rs#L3641`) · M82745, M82746

<a id="pfive-child-api"></a>
## Child api

Float and byte wrappers supply parent masks to shared serial execution.

One mask expected per segment.

**Compared paths** · vector_query.rs:3758–3788 and DiversifyingChildrenFloatKnnVectorQuery.java:74–100, DiversifyingChildrenByteKnnVectorQuery.java

**Commits** · `412267c52`

- vector_query.rs L3758 (`crates/lucene-search/src/vector_query.rs#L3758`) · M82747, M82748

<a id="pfive-test-count-input"></a>
## Test count input

Construct ten-doc summaries with optional skipper counts. Verify all live and three marked docs, clamp negative maxDoc to zero.

Synthetic summaries only.

**Compared paths** · weight_count/tests.rs:4–40 and MatchAllDocsQuery.java, FieldExistsQuery.java:220–271

**Commits** · `074781688`, `cf85e49ba`

- tests.rs L4 (`crates/lucene-search/src/weight_count/tests.rs#L4`) · M82749, M82750, M82751

<a id="pfive-test-count-exists"></a>
## Test count exists

Missing field gives zero and blocks rewrite. Complete norms and skip metadata yield live counts. Partial counts need no deletes unless empty.

Incomplete norms require fallback.

**Compared paths** · weight_count/tests.rs:43–99 and FieldExistsQuery.java:220–271

**Commits** · `074781688`, `cf85e49ba`

- tests.rs L43 (`crates/lucene-search/src/weight_count/tests.rs#L43`) · M82752, M82753, M82754

<a id="pfive-test-count-choice"></a>
## Test count choice

Prioritize skip metadata then points then terms by flags. Missing advertised skipper yields zero. Refuse partial point or term proxies under deletions.

Synthetic counts isolate branch selection.

**Compared paths** · weight_count/tests.rs:102–191 and FieldExistsQuery.java:244–265

**Commits** · `074781688`, `cf85e49ba`

- tests.rs L102 (`crates/lucene-search/src/weight_count/tests.rs#L102`) · M82755, M82756

<a id="pfive-test-count-rewrite"></a>
## Test count rewrite

Require complete coverage across all leaves and reader-level norm count. Empty leaf list passes vacuously.

Supplied counts rather than decoded segments.

**Compared paths** · weight_count/tests.rs:194–233 and FieldExistsQuery.java:120–155

**Commits** · `074781688`, `cf85e49ba`

- tests.rs L194 (`crates/lucene-search/src/weight_count/tests.rs#L194`) · M82757

