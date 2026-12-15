# Follow-up on count and fetch regressions

The new candidate recovers both regressions in the [earlier microbenchmark](search-hot.md) relative to the original coordinator spike baseline. **Release remains blocked.** Generic counts were slower than Lucene in this run. See the [borrowed count follow-up](search-count.md) for the subsequent comparison. The single-worker specialized term count was also 3.7% slower than the original baseline. No HTTP, tail latency, native allocation or peak memory measurements were taken.

## What changed

The first probes did not reproduce the full regression consistently when run without the request scope and Java field replay. This rules out attributing the entire slowdown to lock striping from these measurements alone. Code inspection identified redundant work and the following experiments tested its removal.

* For a positive count limit, zero requested hits and a plain term with no JVM live-document masks, the engine can read document frequency once. Previously it opened postings inputs, built segment views and sought the term for a lower bound. If that did not exceed the threshold, it sought the term again to count. Masked readers retain the live count path. Equality with the threshold stays exact. No-count requests, minimum-score queries and scored hits keep their existing paths.
* Fetch now checks the thread's decompressed chunk before binding the stored-fields reader and looking up read-ahead ranges. The cache stays keyed by segment serial and hidden fields still pass through the existing visitor.
* Fetch lookup diagnostics are now constant strings. A successful lookup previously formatted its error message for every document. The thread also moves one shard path reference between consecutive calls, avoiding shared reference-count updates on repeated hits. The spare holds no reader and is excluded from the active read-failure check. A new path or a second clear releases it.
* The JVM skips zero-length result copies when the hit count is zero. A differential test caught a null array exception in this case, even though the API accepts omitted arrays for size zero.

## Matched runs

Same sbx configuration and data as the earlier run. Each row shows wall ns/op, the median of six JVM medians. Each JVM uses four warmups and seven measured iterations. Each three-build series runs all six build orders. At 32 workers the figures measure inverse aggregate throughput. The wins column compares the last build against the original baseline within the same round. Compare builds within a series because the Lucene controls also moved between runs.

The [reader series](search-reader.csv) compares the original baseline (before), the previous worktree (striped), and single-pass term counts plus lazy reader setup (tuned, library e692bd17132d).

| Operation | Workers | Original | Previous | Reader | Wins / 6 |
|---|---:|---:|---:|---:|---:|
| scope | 1 | 724.5 | 435.25 | 469.2 | 6 |
| java_count | 1 | 1030.3 | 1059.9 | 1003.55 | 4 |
| native_count | 1 | 1834.05 | 1789.15 | 1085.95 | 6 |
| native_term_df | 1 | 626.15 | 607.05 | 696.95 | 2 |
| prefetch100 | 1 | 320.85 | 269.05 | 256.8 | 6 |
| java_fetch100 | 1 | 611890.6 | 582015.05 | 606614.35 | 3 |
| native_fetch100 | 1 | 102624.5 | 104959.2 | 86490.6 | 5 |
| scope | 32 | 525.1 | 209.25 | 211.65 | 6 |
| java_count | 32 | 358 | 373.75 | 358 | 3 |
| native_count | 32 | 679.05 | 640.8 | 396.8 | 6 |
| native_term_df | 32 | 544.4 | 287.15 | 300.6 | 6 |
| prefetch100 | 32 | 215.95 | 219.95 | 207.95 | 3 |
| java_fetch100 | 32 | 148947.65 | 150244.8 | 149447.2 | 2 |
| native_fetch100 | 32 | 39206.45 | 40011.2 | 32204 | 5 |

The [final series](search-shard.csv) compares the original baseline (before), the reader changes (lazy), and the retained candidate including the diagnostic, shard path and Java copy changes (tuned, library c4108f676b70). The original baseline uses its original specialized term invocation. The other builds use the extracted term helper. The same generic count and fetch workloads run throughout.

| Operation | Workers | Original | Reader | Final | Wins / 6 |
|---|---:|---:|---:|---:|---:|
| scope | 1 | 754.6 | 445.15 | 490 | 6 |
| java_count | 1 | 1002.3 | 1052.75 | 1082.95 | 1 |
| native_count | 1 | 2070.05 | 1089.2 | 1127.55 | 6 |
| native_term_df | 1 | 671.15 | 689.7 | 696.15 | 3 |
| prefetch100 | 1 | 334.95 | 276.9 | 205.55 | 6 |
| java_fetch100 | 1 | 618917.5 | 639625.95 | 675138.7 | 4 |
| native_fetch100 | 1 | 101787.6 | 83677.95 | 89468.7 | 4 |
| scope | 32 | 521.85 | 203.4 | 193.8 | 6 |
| java_count | 32 | 354.1 | 378 | 374.25 | 2 |
| native_count | 32 | 688.1 | 400.55 | 389.9 | 6 |
| native_term_df | 32 | 543.9 | 296.9 | 278.9 | 6 |
| prefetch100 | 32 | 226.75 | 205.65 | 168.3 | 6 |
| java_fetch100 | 32 | 161568.85 | 161950.45 | 160810.75 | 4 |
| native_fetch100 | 32 | 35911.2 | 31196.1 | 27699.5 | 6 |

The final changes improved the 32-worker fetch median by 11.2% over the reader build while its single-worker median rose 6.9%. The single-worker Java fetch control also rose 5.6%. The changes were measured together, so their individual contributions are uncertain. Final worker-thread allocations at 32 workers were 136 B/count and around 132,940 B per 100-document fetch versus 296 and 133,517 for the original baseline.

## Isolated work

The [isolated probes](search-isolated.csv) directly compare the previous worktree (tuned) with the final build (opt16) in four alternating pairs. The generic count uses a pre-encoded term without a memory scope. The document tests call the native reader 100 times per operation, check each encoded size and skip field replay and prefetch. Stride 2 reads close hits. Stride 64 spreads them across more chunks. These results include FFM and native buffer release.

| Probe | Workers | Previous ns/op | Final ns/op |
|---|---:|---:|---:|
| count_unscoped | 1 | 677.2 | 298.9 |
| count_unscoped | 32 | 329.5 | 200.1 |
| document_stride2 | 1 | 62007.75 | 47692.2 |
| document_stride2 | 32 | 27824.4 | 18743.7 |
| document_stride64 | 1 | 157360.95 | 117046.5 |
| document_stride64 | 32 | 48251.2 | 39884.95 |

Run `gradle -p opensearch-plugin searchHotBench` for the normal harness or append `-PsearchProbe=true` to run the isolated loops. Use the same dedicated `-PhotIndex` directory for both. The recorded trials invoked JDK 25 directly with the plugin distribution classpath and selected each release library via `-Daccelerated.library.path`.
