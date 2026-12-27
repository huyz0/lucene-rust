# KNN collector logic

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="okcollect-okcollect_adaptive_forward"></a>
## Okcollect adaptive forward

Delegate visit increments, count and limit to the wrapped collector, as in Java's decorator. Forward the Rust block boundary hook too.

Constant wrapper overhead. Adaptive stopping is a Rust extension.

**Compared paths** · knn_collectors.rs:542–550,580–582 ↔ KnnCollector.java:102–130

**Commits** · `5e1834e91`

- knn_collectors.rs L542 (`crates/lucene-search/src/knn_collectors.rs#L542`) · M77875, M77876, M77877, M77880

<a id="okcollect-okcollect_adaptive_offer"></a>
## Okcollect adaptive offer

Pass each score to the delegate and maintain an auxiliary reverse heap of the best requested hits, reporting initial fill or strict improvement of that heap.

Rust adaptive extension. O(hits) auxiliary capacity and O(log hits) per replacement, in addition to delegate work.

**Compared paths** · knn_collectors.rs:551–566 ↔ TopKnnCollector.java:43–53, KnnCollector.java:61–68

**Commits** · `5e1834e91`

- knn_collectors.rs L551 (`crates/lucene-search/src/knn_collectors.rs#L551`) · M77878

<a id="okcollect-okcollect_adaptive_bound"></a>
## Okcollect adaptive bound

Before both queues fill, expose negative infinity. Then scale square-root Euclidean distance or one minus similarity by one plus slack and invert in f32. Nonpositive Euclidean scores give no bound.

Rust opt-in, constant-time transform. Java's ordinary threshold comes directly from the queue head.

**Compared paths** · knn_collectors.rs:567–579,587–598 ↔ TopKnnCollector.java:54–57, Lucene99HnswVectorsReader.java:363–403

**Commits** · `5e1834e91`

- knn_collectors.rs L567 (`crates/lucene-search/src/knn_collectors.rs#L567`) · M77879, M77881

<a id="okcollect-okcollect_heap_storage"></a>
## Okcollect heap storage

Reserve capacity plus one sentinel. Expose logical length and a borrowed slice of heap order, truncate back to the sentinel on clear, and return zero for an empty peek.

Java copies active values for getHeap and reads the backing array for peek. Neither implementation shrinks on clear.

**Compared paths** · knn_collectors.rs:613–617,647–662 ↔ FloatHeap.java:36–40,63–65,91–106

**Commits** · `e795e7001`

- knn_collectors.rs L613 (`crates/lucene-search/src/knn_collectors.rs#L613`) · M77882, M77885, M77886, M77887, M77888

<a id="okcollect-okcollect_heap_sift"></a>
## Okcollect heap sift

Push with upward parent comparisons until capacity. Replace on equality or improvement and descend via the smaller child. Poll moves the last entry to the root and sifts down. O(log k) accepted updates and O(1) rejection.

Positive capacities and finite scores. Empty poll is None in Rust and throws in Java.

**Compared paths** · knn_collectors.rs:620–644,664–705 ↔ FloatHeap.java:51–61,73–82,108–149

**Commits** · `e795e7001`

- knn_collectors.rs L620 (`crates/lucene-search/src/knn_collectors.rs#L620`) · M77883, M77884, M77889, M77890, M77891, M77892

<a id="okcollect-okcollect_heap_lock"></a>
## Okcollect heap lock

Protect the same one-based heap by a mutex. Offer a value or an ascending slice in reverse until first rejection, returning the resulting bottom. Peek, poll and size use the same lock.

O(m log k) for m insertions in one batch under one lock. Rust recovers poisoned guards.

**Compared paths** · knn_collectors.rs:717–764 ↔ BlockingFloatHeap.java:37–65,78–95,104–147

**Commits** · `e795e7001`

- knn_collectors.rs L717 (`crates/lucene-search/src/knn_collectors.rs#L717`) · M77893, M77894, M77895, M77896, M77897, M77898, M77899

<a id="okcollect-okcollect_multileaf_setup"></a>
## Okcollect multileaf setup

Initialize a shared heap reference, one k-entry update heap, k scratch floats and a local heap sized by rounded (1−greediness) times k with a floor of one. Start with a negative infinite global bound. Defaults 0.9 and interval mask 255.

O(k) additional storage per collector. Rust rejects NaN greediness and zero interval.

**Compared paths** · knn_collectors.rs:788–827 ↔ MultiLeafKnnCollector.java:31–91

**Commits** · `e795e7001`

- knn_collectors.rs L788 (`crates/lucene-search/src/knn_collectors.rs#L788`) · M77900, M77901

<a id="okcollect-okcollect_multileaf_forward"></a>
## Okcollect multileaf forward

Delegate k, termination, visits and limits to the local collector. Rust moves the local collector out on request.

Constant-time wrapper operations. No inference of default multi-leaf use.

**Compared paths** · knn_collectors.rs:829–849 ↔ KnnCollector.java:102–131, MultiLeafKnnCollector.java:31–91

**Commits** · `e795e7001`

- knn_collectors.rs L829 (`crates/lucene-search/src/knn_collectors.rs#L829`) · M77902, M77903, M77904, M77905, M77906, M77907

<a id="okcollect-okcollect_multileaf_publish"></a>
## Okcollect multileaf publish

Offer to the delegate and both heaps. Publish sorted updates at first fill and later when visited count masked by interval is zero, reporting local or global change. Until first fill use negative infinity, then max of local and min of noncompetitive bottom and cached global.

O(k log k) for a full drain and publication. The interval is a bit mask.

**Compared paths** · knn_collectors.rs:850–878 ↔ MultiLeafKnnCollector.java:95–132

**Commits** · `e795e7001`

- knn_collectors.rs L850 (`crates/lucene-search/src/knn_collectors.rs#L850`) · M77908, M77909

<a id="okcollect-okcollect_recall_target"></a>
## Okcollect recall target

Rust adds a 17-level effort ladder with a square-root-of-two ratio and baseline at four. Validate target and sample rate in (0,1], and finite nonnegative budget defaulting to 0.05. Round inverse rate to an integer gap at least one.

Configuration only. Java has k and reentry controls without this feedback loop.

**Compared paths** · knn_recall.rs:88–147 ↔ AbstractKnnVectorQuery.java:62–151

**Commits** · `09792c314`

- knn_recall.rs L88 (`crates/lucene-search/src/knn_recall.rs#L88`) · M77927, M77928, M77929, M77930

<a id="okcollect-okcollect_recall_stats"></a>
## Okcollect recall stats

Initialize level counters, atomics and a mutex around 17 decayed statistics. At weight 32 report mean and a lower estimate one standard error below it, flooring variance at half mean times one minus mean. Convert time to saturating u64 nanos and assemble a snapshot.

Rust extension with fixed state size. Relaxed counters and locked estimates may reflect different instants.

**Compared paths** · knn_recall.rs:162–176,236–288 ↔ AbstractKnnVectorQuery.java:62–151

**Commits** · `09792c314`

- knn_recall.rs L162 (`crates/lucene-search/src/knn_recall.rs#L162`) · M77931, M77932, M77933, M77934, M77935, M77936, M77937, M77938

<a id="okcollect-okcollect_recall_schedule"></a>
## Okcollect recall schedule

Increment request number and claim a due sample by atomic exchange to a sentinel after a cumulative timing check. Add search time separately. During the first 64 samples, allow a budget at least as large as search time. Release reschedules immediately.

Rust extension. Budget evaluated before a check, with no interruption of an ongoing check.

**Compared paths** · knn_recall.rs:293–345 ↔ AbstractKnnVectorQuery.java:93–151

**Commits** · `09792c314`

- knn_recall.rs L293 (`crates/lucene-search/src/knn_recall.rs#L293`) · M77939, M77940, M77941, M77942, M77943

<a id="okcollect-okcollect_recall_record"></a>
## Okcollect recall record

Decay each level by 0.99, add valid observations, increment samples and schedule the next check with a warmup gap capped at ten. Move one level higher if below target or lower if the preceding level suffices.

O(levels + observations) under one mutex. Rust-only stale-level samples contribute observations without triggering movement.

**Compared paths** · knn_recall.rs:351–392 ↔ AbstractKnnVectorQuery.java:93–151

**Commits** · `09792c314`

- knn_recall.rs L351 (`crates/lucene-search/src/knn_recall.rs#L351`) · M77944

<a id="okcollect-okcollect_recall_check"></a>
## Okcollect recall check

Sort exact top-k IDs and count membership by binary search over approximate hits. Empty truth yields one. For eligible samples rerun exact and up to four neighbors with approximate slack applied only to neighbors. Record timing and release on failure.

Rust-only. O(k log k) comparisons per recall calculation plus reruns. Skip buffered and nested expansion cases.

**Compared paths** · knn_recall.rs:397–410,485–558 ↔ AbstractKnnVectorQuery.java:93–151

**Commits** · `09792c314`, `f1f4cf1e5`

- knn_recall.rs L397 (`crates/lucene-search/src/knn_recall.rs#L397`) · M77945, M77947

<a id="okcollect-okcollect_recall_search"></a>
## Okcollect recall search

Timed tuned search runs at the selected effort and checks a sample before returning hits. Release a claimed sample on failure. Explicit effort forwards depth and optional slack, while exact sets candidates equal to k, no buffers, no slack and exact mode.

Rust-only controls over the underlying leaf searches. Cost depends on depth and eligibility.

**Compared paths** · knn_recall.rs:420–472,568–630 ↔ AbstractKnnVectorQuery.java:93–151, Lucene99HnswVectorsReader.java:341–403

**Commits** · `09792c314`, `f1f4cf1e5`

- knn_recall.rs L420 (`crates/lucene-search/src/knn_recall.rs#L420`) · M77946, M77948, M77949

<a id="okcollect-okcollect_recall_examples"></a>
## Okcollect recall examples

Construct zero-score sample IDs and specify expected effort endpoints, ratio, clamp, target validation, rounding, budget and top-k overlap including short or empty truth.

Test intent only. No direct Java recall controller counterpart.

**Compared paths** · knn_recall/tests.rs:4–6,23–61 ↔ knn_recall.rs:88–147,397–410 and AbstractKnnVectorQuery.java:62–151

**Commits** · `cf85e49ba`, `09792c314`

- tests.rs L4 (`crates/lucene-search/src/knn_recall/tests.rs#L4`) · M77910, M77912, M77913, M77914

<a id="okcollect-okcollect_recall_cadence_examples"></a>
## Okcollect recall cadence examples

Simulate requests with fixed recall. Specify expected sample indices and totals, warmup cadence and transition, elapsed-time gates with injected counters, and exclusive claim followed by release.

Test intent only. Sequential simulated state in a Rust extension.

**Compared paths** · knn_recall/tests.rs:9–20,64–131 ↔ knn_recall.rs:293–374 and AbstractKnnVectorQuery.java:93–151

**Commits** · `cf85e49ba`, `09792c314`

- tests.rs L9 (`crates/lucene-search/src/knn_recall/tests.rs#L9`) · M77911, M77915, M77916, M77917, M77918, M77919

<a id="okcollect-okcollect_recall_level_examples"></a>
## Okcollect recall level examples

Apply synthetic recall curves to adjacent levels and specify climbing, descent, changed data, minimum samples, ceiling and stale-level behavior. Inspect the selected level and reported confidence estimate.

Test intent only. Simulated observations do not establish real search recall.

**Compared paths** · knn_recall/tests.rs:134–203 ↔ knn_recall.rs:351–392 and AbstractKnnVectorQuery.java:93–151

**Commits** · `cf85e49ba`, `09792c314`

- tests.rs L134 (`crates/lucene-search/src/knn_recall/tests.rs#L134`) · M77920, M77921, M77922, M77923, M77924, M77925, M77926

<a id="okcollect-okcollect_leaf_settings"></a>
## Okcollect leaf settings

Retain target, field and query kind. Reject zero top-k and NaN radial threshold. Start the Rust IVF and disk graph radial cap at 100000 and clamp an override to at least one.

Configuration only. The native radial growth cap has no corresponding Java option.

**Compared paths** · knn_search.rs:86–111 ↔ AbstractKnnVectorQuery.java:62–72, AbstractVectorSimilarityQuery.java:90–111, KnnFloatVectorQuery.java:94–98, FloatVectorSimilarityQuery.java:230–239

**Commits** · `0f6838bae`, `6ed054b8c`

- knn_search.rs L86 (`crates/lucene-search/src/knn_search.rs#L86`) · M77953, M77954

<a id="okcollect-okcollect_segment_params"></a>
## Okcollect segment params

Map zero to automatic probes. Stage matching-dimension F32 IVF fields, bound k by document count and fixed probes by cluster count. Growing probes use a bounded rerank cap. Set the retry floor using live cardinality and field count when a mask exists.

Rust-specific per-segment IVF policy. Field lookup and live bit count costs precede search.

**Compared paths** · knn_search/by_segment.rs:28–42,132–182 ↔ AbstractKnnVectorQuery.java:93–151

**Commits** · `755d31573`, `b209ec127`

- by_segment.rs L28 (`crates/lucene-search/src/knn_search/by_segment.rs#L28`) · M77950, M77952

<a id="okcollect-okcollect_segment_stages"></a>
## Okcollect segment stages

Best-effort filter prefetch. Unfiltered eligible float leaves start probes together, form live-filtered shortlists and then rerank. Retry undersupplied masked leaves individually. Other leaves run alone with growing probes mapped to the maximum. Emit up to k results per leaf with rebased IDs.

Rust-only phased IVF path retains simultaneous shortlists to batch I/O. Java uses a global merge and potential reentry.

**Compared paths** · knn_search/by_segment.rs:50–113 ↔ AbstractKnnVectorQuery.java:93–151

**Commits** · `755d31573`, `8d3b4de12`, `b209ec127`

- by_segment.rs L50 (`crates/lucene-search/src/knn_search/by_segment.rs#L50`) · M77951

