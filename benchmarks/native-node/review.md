# Enhanced search review

**Release remains blocked.** The worktree removes the separate REST shortcut. Requests use OpenSearch's search action and existing transport. This preserves OpenSearch's ownership of routing, task registration, replica selection and partial failures. The optional coordinator probe times an extra merge and leaves the real coordinator result unchanged.

## Correctness findings

* A Security leaf can report physical numDocs while exposing fewer live documents. On the isolated 10% view, the previous Java match-all shortcut returned 1,048,576 instead of 104,860. Wrapped leaves with a live mask now skip the physical match-all shortcut. Term, field-exists and frequency-based terms aggregation shortcuts also check for a mask.
* A field-only role can share the core cache key of a wider reader. With the cache warmed first, the old terms shortcut returned a result for an excluded field. It now checks that the current leaf exposes terms before using the cache. The regression check runs against the real Security wrapper with both an excluded and a masked keyword. This was reproduced at the helper boundary. It does not establish that an HTTP request exposed restricted data.
* A required Boolean wrapper is transparent to the lone-range shortcut. The differential test now uses a single SHOULD with minimum one and asserts that both shortcuts decline the reference query.

## Hot path

The point decoder can deliver aligned document IDs with byte suffixes. The range visitor compares the shared prefix once and checks the live bit only for matching suffixes. Bitset collection also handles inverted ranges. Exact totals skip the lower-bound pass because a lower bound cannot exceed the exact-count threshold. Bounded requests keep the original pass.

[Raw data](review-hot.csv) use the [secured benchmark](secure-count.md) at 10% visibility, 16 segments and 1,048,576 documents. All three engines ran in separate JVMs, in rotating order for three trials. The previous native library is opt21 and the candidate is opt22. Both use the corrected Java checks. Each case reports the median of process medians in microseconds of wall time per operation. At eight workers this measures inverse throughput. The final column is the reduction relative to the previous native build. Neither HTTP nor reader construction is timed.

| Workers | Query | Java | Before | After | Reduction |
|---:|---|---:|---:|---:|---:|
| 1 | and | 117.24 | 55.49 | 57.38 | -3.4% |
| 1 | or | 418.18 | 55.14 | 53.64 | 2.7% |
| 1 | exclude | 392.03 | 51.74 | 49.13 | 5.0% |
| 1 | range32 | 216.75 | 139.08 | 89.58 | 35.6% |
| 1 | range1024 | 430.45 | 258.46 | 114.22 | 55.8% |
| 1 | term_range | 324.35 | 173.02 | 83.81 | 51.6% |
| 8 | and | 154.49 | 33.63 | 25.77 | 23.4% |
| 8 | or | 217.57 | 27.75 | 24.17 | 12.9% |
| 8 | exclude | 175.58 | 23.71 | 22.60 | 4.7% |
| 8 | range32 | 99.17 | 52.40 | 36.11 | 31.1% |
| 8 | range1024 | 141.34 | 90.92 | 43.37 | 52.3% |
| 8 | term_range | 158.40 | 64.17 | 32.03 | 50.1% |

Eleven of twelve median costs improved. The largest gain was 55.8% for the 1,024-value range at one worker. The short AND case rose 3.4%. A [focused repeat](review-and.csv) ran four alternating pairs of fresh JVMs with one worker, -Dsearch.case=and and -Dsearch.iterations=4096. The new build won all four pairs, with median cost moving from 46.32 to 45.06 microseconds. Case order and warmup differ. The repeat does not erase the original result.

## Secured endpoint

The [single-node run](review-routes.json) used the rebuilt Java classes and native library in a disposable OpenSearch 3.9 node with the Security plugin. Four roles searched concurrently with DLS, field exclusions and field masking. All 160 accelerated searches returned the expected exact counts, with zero recorded fallback reasons. All 160 controls with acceleration disabled agreed. These were the six timed shapes plus the full-domain control and match-all. Each role also checked returned sources. The field-only warm-cache test runs separately against the plugin reader.


## Outstanding release evidence

The [distributed follow-up](cluster-pressure.md) tests data-node loss during search, replica promotion, disconnection and resource cleanup, and reports the HTTP latency and memory matrix. The performance gate remains open.

* The [distributed smoke test](distributed_search.py) covers ordered results, a partial failure, strict failure and task cancellation. Earlier [cluster measurements](enhanced-search.md) used an older library. Verify replica retry, disconnect, task cleanup, deadlines and memory release against matching builds under load.
* Internal JSON streaming and the optional streaming HTTP endpoint are still open. The final HTTP response is buffered. Task lifetime through the last streamed chunk has not been tested.
* The [previous allocation and peak RSS matrix](secure-count.md) did not pass the strict memory criterion. The current hot-path timing run records JVM allocations and whole-process RSS only. Repeat the full matrix including native allocations, p95, p99 and concurrent fetch backpressure before promoting.
* The workspace gate, per-file coverage and full quality review are outstanding. This review covers the coordinator-spike checkout based on 20979b9e2. Reconcile with upstream before release.

To reproduce, follow the secured benchmark instructions with both libraries, run SecureCountBench in verify mode for the warmed field-only view, then run `python3 benchmarks/native-node/review_hot.py` from the prepared sbx directory with secure_trials.py importable. The Java control and native timing processes share the index. SHA-256 of the candidate library is `6704431292f81a41040ecc4250bc0243e64b8d31df7d2d24625e5fdcc70fad6f`.
