# Distributed search and Security experiments

**Keep this as a worktree experiment.** The final build lowered allocation for every count case but missed the strict performance requirement. With all policies active the unpaced page lost 16.2% throughput and took 21.7% longer at p99 than Java. Pacing narrowed that gap. The largest allocation improvement inside the plugin came from avoiding repeated reflective method discovery during masking. The process RSS differences were too small and inconsistent to establish a memory win.

### Final results at 64 clients

Each pair is **accelerated / Java**. Allocation includes JVM and native bytes in decimal MB per request. Peak is the sum of process RSS in MiB.

| Policy and request | Requests/s | p95 ms | p99 ms | Peak MiB | Allocation MB |
|---|---:|---:|---:|---:|---:|
| Combined count | 754 / 749 | 129 / 127 | 140 / 137 | 5116.5 / 5116.8 | 1.049 / 1.416 |
| Combined page | 211 / 252 | 425 / 361 | 489 / 402 | 5116.8 / 5117.1 | 4.747 / 4.660 |
| Combined paced | 202 / 212 | 423 / 379 | 451 / 431 | 5117.8 / 5117.2 | 4.720 / 4.655 |
| Read-only paced | 191 / 201 | 474 / 447 | 528 / 496 | 5123.3 / 5123.0 | 2.927 / 3.134 |
| DLS paced | 220 / 199 | 391 / 433 | 442 / 466 | 5121.8 / 5121.9 | 2.923 / 2.904 |
| FLS paced | 208 / 221 | 440 / 383 | 502 / 431 | 5120.8 / 5120.5 | 4.247 / 4.440 |
| Masking paced | 210 / 211 | 397 / 407 | 464 / 478 | 5119.2 / 5119.5 | 4.607 / 4.792 |

[All cases and variants](policy-results/summary.csv) · [Timing samples](policy-results/final-bench.jsonl) · [Allocation counters](policy-results/final-alloc.jsonl) · [Final count microbenchmarks](policy-results/last-bool.csv)

The input accelerated path used 5.186 MB per combined paced page. The final build used 4.720 MB, about 9% less. For counts the corresponding numbers were 1.431 and 1.049 MB. The earlier cache trial slightly beat Java on paced throughput and p99. The final trial did not repeat this result. Java itself varied from 167 to 239 requests/s across the pooled combined paced runs, so comparing different restarts directly is unreliable.

The complete series validated 100,352 timed requests, 16,896 allocation requests and 10,240 profiled requests, excluding warmup. The final build accounted for 9,600 accelerated and 9,600 Java calls. All accelerated measurements had zero observed shard query fallback and zero reported accelerated errors. The counters confirmed 256 accelerated reads per fetched page. This workload is intentionally eligible. The result does not establish a zero fallback rate for arbitrary queries or unsupported Security configurations.

Ten plugin JUnit tests passed on the final library. Ten native fetch tests passed before the final SIMD cutoff, and the SIMD differential and codec suffix tests passed with that cutoff. The standalone Java harness did not enable the incubator Vector API. The full workspace coverage gate needs more than the available sandbox target space. Replica kills, task cancellation under failover, arm64, long-running heap retention and additional Security versions were not revalidated here.

### Next changes in priority order

1. Isolate the masking accessor cache in a small change and test cold and warm runs with randomized starting engine. It removes exception construction without storing decisions.
2. Instrument the fetch plan hit rate, frame fill ratio, single-hit retries, native bytes by allocation site and time spent inside the Security visitor. The final combined paced case saved 583 KB of JVM allocation versus Java but spent another 648 KB in native code. Measure the unpaced regression before expanding pooling.
3. Keep the existing Java transport. Inspect shard serialization, source filtering and coordinator queue times separately. Do not pass raw source around Security. SIMD parsing and a streaming endpoint remain separate from standard search. Neither addresses the dominant measured cost.
4. Recheck both range densities at high concurrency. One-worker narrow range took 5.2 µs against Java's 13.7 µs, but at 64 workers that case lost at 6.19 versus 5.65 µs per operation. Repeat on ARM and real mixed-deletion indices before promotion.

## What the profiles show

The strongest plugin-level signal came from reflection. In the original masking path every field could trigger a superclass walk to locate an inherited rule method. The allocation stacks included Class.getDeclaredMethod, NoSuchMethodException and fillInStackTrace. The candidate resolves the three known accessor signatures once per exact runtime class via ClassValue. It invokes the appropriate method on the current rule every time. There is no cross-request caching of policy values, users, visibility, field contents or mask output. A missing or inaccessible method still selects the existing fallback.

In [the lookup samples](policy-results/accessors.csv), stacks containing declared-method lookup accounted for about 24% of sampled allocation weight for masking alone and 16% for the combined role. Neither profile had sampled lookups after caching. Sample weights are noisy, particularly for long-lived workers. The separate allocation probe shows a drop of 389 KB per masking count and 380 KB per combined count between opt and cache. That change is more credible than the raw throughput difference because Java throughput also moved substantially.

| Policy | Security | Transport and streams | JSON parse | JSON write |
|---|---:|---:|---:|---:|
| Read only | 18.4% | 23.8% | 0.5% | 1.7% |
| DLS | 20.2% | 25.1% | 0.4% | 1.2% |
| FLS | 21.1% | 22.3% | 3.2% | 7.0% |
| Mask | 22.1% | 19.5% | 3.2% | 6.9% |
| Combined | 23.1% | 19.3% | 3.8% | 8.7% |

These are selected shares of JVM execution samples in the cache run across the three nodes. Security is enabled for the read-only control. JSON includes work done on source documents. The share attributable specifically to the HTTP request parser cannot be inferred from this table. See [per-node categories](policy-results/profile.csv).

### Allocator and scheduled arrivals

The opt build with OpenSearch's pooled allocator consumed 5.13 MB per combined paced page, against 8.37 MB when forced unpooled. The Java controls consumed 4.69 and 7.85 MB. The pooled configuration did not win consistently on latency or process RSS. Omit the allocator property and inspect the node startup log to verify that OpenSearch selected opensearch_configured on this heap and collector. Treat this as a deployment experiment. Changing the network allocator inside the plugin would affect unrelated traffic.

In the second round of the [scheduled test](policy-results/scheduled.csv), cache and Java both delivered about 119.5 requests/s. The p95 and p99 latencies were 101 and 113 ms for cache, 103 and 121 ms for Java. The first round reached 2,631 ms p99 on cache. Accelerated search always ran first in the first round after a node restart. The cold-start penalty is confounded by engine order and requires another experiment before attributing it to either implementation.

### Microbenchmarks

* [Boolean and range counts](policy-results/opt-bool.csv) used a separate Java-written single-segment index with 1, 8, 32 and 64 workers. At one worker, narrow range took 5.85 µs accelerated and 18.68 µs in Java. The original accelerated build took 5.49 µs in [its own run](policy-results/base-bool.csv). This does not establish an improvement over the original plugin.
* [SIMD suffix filtering](policy-results/byte_bench.csv) was fast for counts but dense bit enumeration was up to 3.5 times slower than the scalar visitor. The [first width cutoff](policy-results/hybrid.csv) still lost on broad predicates. Inlining and indexing equal ranges restored scalar performance in [the final cutoff](policy-results/cutoff.csv). For 1,024 bytes, sparse visitation took 52 ns versus 486 ns scalar and dense visitation took 486 ns versus 489 ns. The heuristic uses the width of the predicate, so skew can defeat it. Columns 0 through 3 denote scalar count, SIMD count, scalar visit and candidate visit in order.
* [Java serialization](policy-results/stream.csv) took 217 µs and 692,488 allocated bytes per response for the growing array, 111 µs and 33,344 bytes for the direct sink and 119 µs and 33,368 bytes for reusable chunks. The array is a comparison implementation. OpenSearch need not use that exact buffer strategy. The checksum sink consumes bytes synchronously and cannot model network ownership or slow readers.
* [Rust parsing](policy-results/reader.csv) took 542 ns for the short query with SIMD versus 577 ns scalar and 1,018 ns using Java XContent. The long plain string took 600 ns versus 1,367 and 1,844 ns. Escapes reversed the ranking with 8,659 ns SIMD versus 4,911 ns Java. These are medians after discarding the first round. Neither the Rust parser nor the streaming sink replaces the ordinary OpenSearch REST pipeline. The existing RestChannel sends a complete RestResponse, and the plugin does not control standard search parsing or shard-to-coordinator SearchHit serialization.

## What changed

The candidate uses a bounded writer inside the plugin's existing stored-fields call. The encoder produces the same per-field format into either a vector or a caller-owned slice. The FFI layer keeps the initial frame count unpublished until the loop completes. If a document overflows, only preceding complete frames count. Error results invalidate the entire buffer. No Rust pointer survives the call.

Java reuses up to 1,024 document IDs and tracks contiguous ranges by exact leaf identity. End-of-fetch cleanup drops wrapper references, and nested fetches do not share active frames. A little-endian heap page starts at a power of two from 4 to 64 KiB based on actual bytes used. Breaker accounting still reserves the full maximum on first fill. The page stays on its worker. Neither the stored fields visitor nor the Security wrapper is bypassed.

The shard query path reuses up to 1,024 doc IDs and 2,048 sort values per worker. Reentry and larger requests get independent arrays. Score-only results decode the score directly. Ordinary field sorts still produce Lucene FieldDocs, as required for distributed reduction. No coordinator, core, REST handler, task, retry or Java networking change is included.

The BKD experiment operates on already decoded byte suffixes for crossing cells. Unsigned saturating differences set a bit when the suffix lies between both bounds. The visit path uses a straight scan above 64 selected byte values or on non-AVX2 builds. It preserves input order and delegates live-doc checks to the existing visitor. The count path uses population count and a scalar tail. Only AVX2 builds use the intrinsic path.

## How to read the measurements

The Java control switches both accelerated search and accelerated fetch off. Both modes share an accelerated-engine index and the same security plugin. The Java numbers are not from a separate stock installation. Each of three local OpenSearch 3.9 processes has a 1,280 MiB heap. One routes requests, two hold data. The index has 65,536 documents, four primary shards and one replica. Queries bypass the request and query caches. This is a loopback TLS experiment in a single sbx guest.

Five read-only users separate the unrestricted control, DLS (first half of numeric IDs), FLS (exclude secret), masking (private_id) and all three. All users have access to the first 256 sorted hits. DLS changes the total and query work, and this test cannot isolate policy overhead from selectivity. The setup checks a 30,000-bucket aggregation. Before measurement each policy compares Java and accelerated hits for the count and page cases. Each timed response is parsed and checked for totals, successful shards, IDs, ordered source data and field visibility. Validation runs after the response timer but competes for client CPU between calls.

* Count uses a boolean filter combining a term and numeric range. Page sorts by n ascending and returns 256 sources with 1 KiB payloads. Paced uses the same body with a 1 ms pause between 16 KiB reads. Both page modes use a small receive buffer.
* Each closed-loop cell runs 64 persistent clients with 256 calls per trial after warmup. Engine and policy order reverse for the second trial. The summary uses medians of trial throughput and nearest-rank latencies, with the higher sampled peak RSS. Two trials do not give stable confidence intervals, especially at p99.
* RSS is the sum across three JVM processes, sampled every 20 ms. This includes retained memory, mapped and shared pages. It is order-sensitive. Allocation trials use separate instrumented plugin copies and 128 calls per cell. Bytes per call combine the JVM thread-allocation counter and native allocator requests. Background activity is included. Allocation volume is not retained memory.
* Scheduled trials request 120 arrivals/s for 2,048 calls per engine per round under all three policies. Latency starts at scheduled arrival, including backlog. The first engine after restart can pay for compilation and cache warmup.
* Native coverage uses four accelerated shard query increments per request and 256 accelerated document reads per page. These counters cannot identify every internal retry or distinguish batch replay from single-document replay.
* Profile runs record 1,024 accelerated pages per policy with 32 clients and JFR on all three nodes. The first recognised stack category receives the sample. Allocation sample weights and execution counts are separate. These shares are approximate and cannot be added to native wall time.
* The JSON tests run separately. The OpenSearch XContent writer serializes a synthetic 256-hit SearchResponse to a growing byte array, a synchronous checksum sink or reusable 16 KiB chunks. All three outputs must compare byte for byte. The Rust token reader uses the serverless format source and the coordinator SIMD adapter. It checks each workload and corruption at every byte against the scalar reader. These multiline inputs cover integer query DSL only. Java uses XContent and materializes strings, Rust borrows simple strings. This is not a substitute for query validation or measurements inside HTTP.

## Reproduction

The raw files record a sequence of worktree snapshots. The final variant is the source in this worktree. Earlier names are historical. Base is the input worktree, opt adds the fetch, sorted scratch and initial SIMD experiments, cache adds the reflective dispatch cache and final adds the SIMD cutoff. Forced denotes an unpooled allocator. To reproduce final alone, build both plugin copies from the current checkout. Start with bash policy.sh node last setup final on a fresh disposable data path. Prepare the instrumented copy after setup, then run the two final commands below.

Use the isolated staging layout from [the original experiments](README.md). Keep the baseline and candidate builds separate. In the staging directory, use secure28 and allocsecure28 for the normal and instrumented distributions, with the matching compiled Java classes and libraries. Recreate the allocation distribution after the initial setup with prepare_pressure_probe.py. Compile ReadProfile.java into checks30. Supply fresh disposable demo passwords via env28.sh as in the original run. Keep recordings private because JVM settings and paths can appear in them.

```bash
bash policy.sh node base setup base
bash policy.sh node base bench base
bash policy.sh node base alloc base
POLICIES=all TARGET_RPS=120 bash policy.sh node base bench base-fixed
# Replace both plugin jars with the candidate, keeping the allocation probe in allocsecure28.
bash policy.sh node opt bench opt
bash policy.sh node opt alloc opt
bash policy.sh node opt bench opt-profile
POLICIES=read,all bash policy.sh node opt bench opt-forced
POLICIES=read,all bash policy.sh node opt alloc opt-forced
POLICIES=all TARGET_RPS=120 bash policy.sh node opt bench opt-fixed
POLICIES=all TARGET_RPS=120 bash policy.sh node opt bench opt-forced-fixed
# Update both plugin jars with the masking method cache.
bash policy.sh node opt bench cache
bash policy.sh node opt alloc cache
bash policy.sh node opt bench cache-profile
POLICIES=all TARGET_RPS=120 bash policy.sh node opt bench cache-fixed
# Rebuild the native libraries with the visitor cutoff into last30.so and lastalloc30.so.
bash policy.sh node last bench final
bash policy.sh node last alloc final
```

Use a separate GC log per JVM (logs/gc-%p.log) for simultaneous launches. A shared launcher GC log caused one startup race before this fix. The launcher expects base30.so, basealloc30.so, opt30.so and optalloc30.so. It overwrites the staged native library only when the nodes are stopped. Omit the allocator override for the pooled trials. The forced variant supplies the unpooled property. The harness verifies the resulting allocator in every node log. No plugin code changes a node-wide allocator setting.

For the JSON tests, copy the serverless format crate's src/json.rs, src/json/strings.rs, src/error.rs and the coordinator tool's scan.rs next to reader.rs, StreamBench.java and json.sh. Run bash json.sh run with the same Rust and JDK paths as the release build. Compile byte_bench.rs in place as described in its header. Run summarize_policy.py beside policy-results to regenerate the two summaries.
