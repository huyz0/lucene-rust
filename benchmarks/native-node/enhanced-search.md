# Enhanced search feasibility on OpenSearch 3.9.0

**Release blocked.** The candidate failed to demonstrate consistent improvements over standard accelerated search. These short trials are useful for locating regressions. They do not qualify a release.

## What ran

The baseline used the Java plugin at `20979b9e2` with the old shortcut disabled. The candidate used the Java changes in the coordinator spike worktree, with the shortcut removed. Both used the same locally cached Linux native binary (ABI 202). The native library was not rebuilt from the spike. Stock was a separate OpenSearch JVM without the accelerated plugin. Java 25 compilation used the pinned distribution jars and warnings as errors.

Each build started with a fresh data directory, 768 MiB heap and three active processors under WSL. Each indexed the same 10,000 documents into one shard with no replicas. The two accelerated nodes used accelerated indexing. Each node merged to one segment. These are equivalent generated documents, not identical snapshots. The client checked matching hit responses and totals before timing. The requests bypassed the request cache.

Run `search_trials.py baseline=URL candidate=URL stock=URL` on the Linux host of three disposable nodes. The script creates and removes its own temporary index. It warms up each shape with 100 requests. Each cell below averages two passes in opposite build order, with 512 requests per pass at 1, 8 and 32 clients and 640 at 64 clients. Percentiles are means of per-pass percentiles. Latency includes the loopback HTTP round trip. RSS is the mean of process peaks sampled every 10 ms, including mapped pages. It does not measure allocation rate or guarantee observation of brief peaks.

## Clean JVM trials

| Shape | Clients | Build | Requests/s | p50 ms | p95 ms | p99 ms | Sampled peak RSS MiB |
|---|---:|---|---:|---:|---:|---:|---:|
| count | 1 | baseline | 606.2 | 1.76 | 2.67 | 3.2 | 1116 |
| count | 1 | candidate | 517.25 | 2.02 | 3.32 | 4.04 | 1103.4 |
| count | 1 | stock | 527.8 | 1.9 | 2.88 | 3.32 | 1053.7 |
| count | 8 | baseline | 4526.55 | 1.86 | 3.24 | 4.26 | 1116.6 |
| count | 8 | candidate | 3825.75 | 2.24 | 5.06 | 20.91 | 1104.8 |
| count | 8 | stock | 4032.25 | 1.94 | 3.56 | 9.59 | 1054.8 |
| count | 32 | baseline | 4479.35 | 4.93 | 13.34 | 19.86 | 1124.9 |
| count | 32 | candidate | 3938.65 | 5.23 | 17.89 | 41.98 | 1105.35 |
| count | 32 | stock | 3743.25 | 5.54 | 29.11 | 36.01 | 1055.4 |
| count | 64 | baseline | 3643.2 | 10.97 | 36.96 | 44.93 | 1127.45 |
| count | 64 | candidate | 4534.9 | 10.48 | 24.64 | 32.3 | 1105.7 |
| count | 64 | stock | 4804.35 | 8.16 | 28.93 | 44.63 | 1056.1 |
| fetch | 1 | baseline | 348.7 | 2.72 | 3.87 | 4.59 | 1129.85 |
| fetch | 1 | candidate | 451.65 | 2.21 | 3.65 | 5.77 | 1108.85 |
| fetch | 1 | stock | 434.4 | 2.24 | 3.18 | 3.66 | 1063 |
| fetch | 8 | baseline | 2238.85 | 3.01 | 5.88 | 12.92 | 1130.45 |
| fetch | 8 | candidate | 2206.4 | 3 | 6.26 | 16.33 | 1109.15 |
| fetch | 8 | stock | 1857.2 | 3.26 | 8.18 | 16.18 | 1063.4 |
| fetch | 32 | baseline | 2579.25 | 8.47 | 26.39 | 33.47 | 1130.95 |
| fetch | 32 | candidate | 2244.8 | 8.59 | 33.92 | 51.13 | 1109.55 |
| fetch | 32 | stock | 1830.3 | 11.34 | 37.71 | 52.37 | 1063.85 |
| fetch | 64 | baseline | 2449.65 | 23.39 | 78.49 | 106.72 | 1131.3 |
| fetch | 64 | candidate | 3004.65 | 13.76 | 42.07 | 60.63 | 1109.9 |
| fetch | 64 | stock | 2836.1 | 15.13 | 44.47 | 103.66 | 1064.05 |

The count returns no hits and fetch returns 100 sorted hits with 1 KiB text fields. Candidate throughput and p99 improved at 64 clients on both shapes. At 32 clients both shapes lost throughput and had worse p99. These are small samples with substantial run-to-run variation. The earlier run after differential tests showed higher RSS for the candidate. Fresh JVMs reversed the RSS ordering. Treat memory gains as unproven.

## Functional evidence and remaining work

- The paired matrix passed twice after pinning index sort to make ties repeatable across independent merges. The two seeded suites each made 100 requests with no differences. The accelerated query counter increased by 52 and 93 respectively.
- Eight shards with replicas on three nodes returned 9,000 hits in order and a correct sum. A deliberately incompatible ninth shard produced partial results when allowed and a search error in strict mode. The task test observed parent and child search tasks, cancellation and disappearance in 56.5 ms on one updated-build run. This measurement includes client polling. It does not prove p99, native interruption, replica retry or release of all memory.
- The three-node Security test exercised document filtering, excluded fields, masking and a terms aggregation through each coordinator. The candidate recorded 24 accelerated shard executions across three searches. A separate stock cluster passed the same access assertions.
- Before release, repeat with a matching built native library and fixed index snapshots, broader workloads, Security and backpressure. Measure JVM and native allocation bytes, simultaneous peak memory, task cleanup, disconnect latency, failover and retries. Internal JSON streaming and the separate HTTP streaming work remain open.
