# Search optimisation experiments

[Follow-up with separate Security profiles, pooled fetch and the masking method cache](policy.md). The overlay scripts below target the earlier worktree snapshot, before the bounded writer and scratch buffers were integrated.

**Keep the existing production path.** No candidate met the required across-the-board improvement over Java and the current accelerated path. The strongest memory result was in Java networking. In a matched 1,280 MiB heap experiment, the allocator OpenSearch chose automatically cut combined allocation per paced request by 37% on accelerated search and 39% on Java. Peak RSS did not fall. This helps both engines.

[Full tables](#distributed-results) · [Raw data](results/) · [Validation](results/validation.txt) · [Reproduction](#reproduction-notes)

### Final combined test

Security, 64 clients, 256 sorted hits, 1,280 MiB heaps per JVM, pooled Java transport. The accelerated side used the direct native output sink and reusable per-thread arrays for a single 256-entry sort key. Both modes shared the same index. Java means the query and fetch settings were off. It still uses the same accelerated indexing engine.

| Read behaviour | Mode | req/s | p95 ms | p99 ms | Peak MiB | Allocated KiB/req |
|---|---|---:|---:|---:|---:|---:|
| Immediate | Java | 111.2 | 1,027.6 | 1,146.9 | 5,053 | 4,660 |
| Immediate | Accelerated | 133.8 | 736.6 | 817.8 | 5,050 | 5,121 |
| Paced | Java | 159.1 | 605.8 | 713.1 | 5,066 | 4,628 |
| Paced | Accelerated | 150.6 | 572.0 | 645.9 | 5,063 | 4,995 |

The paced rounds separately measured 145.2 versus 135.5 req/s and 156.4 versus 192.6 req/s for accelerated versus Java. The ranking flipped. Absolute throughput also moved substantially between restarts, including the Java reference. Use these results to pick experiments, not production capacity. The controlled combined run does not isolate an individual change.

### Allocation experiment

The original 768 MiB heap selects unpooled Netty buffers. Setting the system property opensearch.use_unpooled_allocator to false still selected unpooled on this specific 3.9.0 build. The local NettyAllocator bytecode returns true from useUnpooled for both explicit branches. That trial is labelled as a repeated control. I then used identical 1,280 MiB heaps with the property true versus omitted. [Startup records](results/allocator.log) confirm unpooled versus opensearch_configured on all three nodes for timing and allocation. In this distribution the latter constructs PooledByteBufAllocator.

Comparing those two larger-heap trials, at 64 paced clients the current accelerated path went from 8,068 to 5,069 KiB/request, while peak RSS changed from 5,037 to 5,051 MiB. Adding direct output and scratch reuse brought allocation down to 4,995 KiB/request in the separate combined run. Java went from 7,608 to 4,607 KiB/request with pooling alone. These are cross-process observations, with no randomised order for the allocator. Do not change production heap sizing on this evidence alone.

### Scope and verification

36,864 timed requests, 9,216 allocation requests and 1,024 profiled requests passed validation, excluding warmup. The measured accelerated modes recorded four accelerated shard queries per request, no reported native query errors, and 256 native fetches per page. The query path counters cannot establish absence of internal retries. Eight Java tests passed in each combination of reference/direct output and heap/borrowed replay. Tests included an oversized frame, visitor failure, nested access, cancellation, phase cleanup, bool/range counts and refresh. The experiment did not repeat a data-node kill under each variant, run a workspace-wide coverage gate, or establish long-running behaviour. The normal plugin and core sources were left unchanged by these experiments.

## What to pursue

1. Profile the lifetime of the response through shard transport, security filtering and the coordinator. In the secured recording these paths account for a far larger share of JVM samples than query parsing. Keep policy enforcement in the existing wrappers. Measure source filtering and masking independently before changing either.
2. Retest the most promising allocator and buffer changes in long, warmed, fixed-rate trials with matched data. Retain the Java HTTP transport. A faster loop can still lose at the tail if it increases GC, queueing or retained memory.
3. Optimise the compressed point visitor only where it already has dense, contiguous values. Never expand a sparse BKD block just to use the vector kernel. Include live masks, deletions, mixed precision, boundary values and arm64.
4. Defer the borrowed Java replay and additional unsafe copying. Avoid taking over OpenSearch's REST parser or coordinator to realise a microbenchmark result.

## What ran

This is a worktree experiment. The existing plugin remains the reference. The overlay scripts only change disposable sbx copies. No plugin settings or production wire formats were added. [Experiment plan](plan.md).

The Linux sandbox used 6 CPUs, 12 GiB RAM, Rust 1.97.1, JDK 25 and OpenSearch 3.9.0. CPU hardware events were unsupported in the VM. The request harness reused the [cluster pressure setup](../cluster-pressure.md) and [restricted user](../fetch-batch.md). All secured modes ran on accelerated indexing, with Java or accelerated query and fetch selected dynamically. Except for the matched large-heap trials, the coordinator and two data nodes used 768 MiB heaps, four primary shards and one replica. Each run checked total hits, ordering, visibility, masked fields, payloads, all four shard successes, counters and drained resources.

Timing cases used 8 and 64 closed-loop clients. Each cell pools 2 rounds of 256 calls in reversed engine order. The same warmup count and query shapes were used. Both fetch modes request 16 KiB socket buffers. Immediate clients read to completion, paced clients sleep 1 ms between 16 KiB reads. Client validation follows the latency timer and reduces achieved throughput. The same query is easier to serve after a JVM has warmed. Paced runs follow immediate ones, so a faster paced result does not show that waiting improves performance. Each variant restarted the nodes. Compare against its own Java control first.

Each node JVM was sampled for process RSS every 20 ms and peak sums include pre-existing resident memory. Allocation traffic is a separate 128-request run with a JVM thread allocation counter and Rust allocator probe. It includes off-request activity. A few requests determine p99 and the environment showed substantial variation. No confidence intervals or sustained-load guarantees are implied.

## JVM profile

Interactive flame graph generated by flame.py · [JFR category totals](results/tls-profile.csv)

A separate three-JVM recording captured the existing accelerated path with Security, 32 immediate clients and 1,024 timed pages of 256 hits. The recording also covers warmup and measurement setup. Java stack frames are grouped by the first recognised category from the sample leaf outward. The group names are a heuristic. For example JSON code below a Security wrapper can be classified under either area depending on the sampled leaf. Read the flame graph for the call chain. JVM execution samples are neither end-to-end wall time nor a measure of Rust CPU. Native-method samples often represent waits and are shown separately.

| Group | JVM execution samples | Estimated allocation weight |
|---|---:|---:|
| Transport and stream methods | 19.7% | 7.0% |
| Security | 18.7% | 14.0% |
| TLS | 15.7% | 2.4% |
| Netty | 13.5% | 27.2% |
| JSON output | 3.8% | 4.2% |
| JSON parsing | 1.8% | 2.9% |

There were 3,222 execution samples and 1,918 native-method samples. The JSON category can include response and stored-source parsing. Several large allocation stacks terminate at Netty heap buffers or SearchHit deserialisation via StreamInput.readBytesReference. This is a reason to investigate buffer ownership, not proof that any one allocation can be elided. The reported GC durations sum to 2,672 ms across three JVMs. They may overlap and do not represent per-request pauses.

## Isolated results

[StageBench.java](StageBench.java) reports the median of three JVM medians, each with four warmups and seven measured loops. The allocation probe runs separately for native bytes. No allocation metric includes the benchmark input built before the timed loop.

| Stage | Median µs | JVM bytes/op | Native bytes/op |
|---|---:|---:|---:|
| Parse request tokens using OpenSearch XContent | 2.93 | 1,680 | — |
| Encode Lucene term | 0.29 | 176 | 0 |
| Java term count | 3.77 | 5,096 | 0 |
| Native term count with pre-encoded bytes | 1.40 | 240 | 0 |
| Java stored fields, 256 hits | 365.95 | 1,742,464 | 0 |
| Native scalar fetch | 167.90 | 383,056 | 617,715 |
| Current batch and heap replay | 140.91 | 354,448 | 91,595 |
| Direct native output and heap replay | 137.19 | 342,160 | 83,187 |
| Current batch and borrowed direct replay | 153.13 | 428,088 | 91,595 |
| Direct native output and borrowed direct replay | 152.89 | 428,088 | 83,187 |

The index has 16,384 documents in one Java-written segment with deterministic random 1 KiB stored values. All 256 values are compared byte for byte against Lucene before timing. No HTTP, masking, routing or breaker is included. The direct output sink writes field bytes directly from the visitor into the bounded caller buffer. It saves a temporary vector and one copy. Its 136–141 µs range overlaps the existing 135–150 µs range. The borrowed variant uses a confined arena with a 64 KiB page per fetch. Direct replay creates additional Java views and input objects. The request-scoped arena cost is included. The timing does not separate arena creation from replay.

| Structural proxy | Median µs | JVM bytes/op |
|---|---:|---:|
| Eager object rows | 30.39 | 123,008 |
| Eager rows with reusable primitive inputs | 29.22 | 110,688 |
| Flat arrays with late winner objects | 9.95 | 36,976 |
| Flat arrays plus scratch reuse | 8.57 | 24,656 |
| Flat arrays without final objects | 3.95 | 3,136 |
| Materialise 268 KB of JSON in a growing byte stream and copy it | 748.14 | 1,200,000 |
| Write the same shape to a counting sink | 566.46 | 448 |

The structural experiment uses four sorted runs of 256 synthetic long keys with ties. The eager version uses the real SortEncoder.hits for candidates, and both materialising versions build the top 256 winner objects. All paths check the same order checksum. This isolates representation cost. It does not replace OpenSearch's distributed reduction and does not model network reads or mixed sort types. Java must still deliver the required result types. The JSON comparison uses a counting stream to measure the ideal case without output ownership. It does not show that OpenSearch uses the copying implementation or that a socket would incur only 448 bytes.

## SIMD and copy tests

[Kernel source](../../../crates/lucene-util/tools/search_kernels.rs) · [raw results](results/kernels28.csv)

The x86-64-v3 build compares compiler-optimised Rust with explicit AVX2. The unit of work is a decoded array of 65,539 signed values plus one 0/1 visibility byte per value. The AVX2 range loop took 9.4–10.0 µs versus 20.5–21.2 µs across 1%, 10% and 100% visibility. It checks tails and inclusive lower and exclusive upper bounds. Real Lucene points use different layouts and can skip whole cells.

The scanner identifies escapable bytes in already valid UTF-8. It does not parse JSON, validate UTF-8 or implement a complete serializer. On 1 KiB ASCII, scanning took 50 versus 287 ns and escaping took 75 versus 1,149 ns. The heavily escaped case took 1,674 versus 3,143 ns. On 13 bytes the scan took 7 versus 6 ns. Escaped outputs were compared on all input prefixes. The safe 32 KiB copy took 1,002 ns and the raw pointer copy took 994 ns, a difference too small to justify expanding unsafe code.

## Distributed results

All allocation columns are KiB per request. Peak is combined RSS in MiB.

### Standard indexing, current plugin

[Timings](results/plain-base-bench.jsonl) · [Allocations](results/plain-base-alloc.jsonl)

| Shape | Clients | Read mode | req/s | p95 ms | p99 ms | Peak MiB | JVM KiB | Native KiB | Total KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| count | 8 | Java | 209.5 | 81.46 | 126.78 | 3321.13 | 1771.59 | 0.0 | 1771.59 |
| count | 8 | accelerated | 423.27 | 38.31 | 46.88 | 3304.95 | 726.01 | 552.13 | 1278.14 |
| count | 64 | Java | 459.19 | 307.48 | 320.95 | 3309.86 | 1591.19 | 0.0 | 1591.19 |
| count | 64 | accelerated | 595.29 | 210.38 | 243.36 | 3309.17 | 582.7 | 552.13 | 1134.83 |
| immediate | 8 | Java | 98.76 | 116.29 | 150.09 | 3311.52 | 4063.22 | 0.57 | 4063.79 |
| immediate | 8 | accelerated | 101.77 | 99.55 | 110.16 | 3310.93 | 3125.9 | 637.8 | 3763.7 |
| immediate | 64 | Java | 232.77 | 413.28 | 480.34 | 3312.34 | 3250.65 | 0.57 | 3251.22 |
| immediate | 64 | accelerated | 232.78 | 403.94 | 445.09 | 3311.97 | 2349.73 | 632.07 | 2981.81 |
| paced | 8 | Java | 79.42 | 120.42 | 138.06 | 3313.11 | 4041.01 | 0.57 | 4041.58 |
| paced | 8 | accelerated | 83.52 | 109.94 | 122.32 | 3312.61 | 3140.03 | 640.99 | 3781.02 |
| paced | 64 | Java | 230.88 | 371.24 | 431.64 | 3313.47 | 3618.23 | 0.57 | 3618.8 |
| paced | 64 | accelerated | 224.67 | 371.35 | 437.32 | 3313.31 | 2412.38 | 627.61 | 3039.99 |

### Standard indexing, direct output plus scratch reuse

[Timings](results/plain-pair-sink-reuse-bench.jsonl) · [Allocations](results/plain-pair-sink-reuse-alloc.jsonl)

| Shape | Clients | Read mode | req/s | p95 ms | p99 ms | Peak MiB | JVM KiB | Native KiB | Total KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| count | 8 | Java | 334.09 | 50.55 | 75.48 | 3327.79 | 1814.78 | 0.0 | 1814.78 |
| count | 8 | accelerated | 536.22 | 26.43 | 31.82 | 3303.93 | 742.59 | 552.13 | 1294.71 |
| count | 64 | Java | 648.63 | 182.72 | 218.24 | 3305.31 | 1669.11 | 0.0 | 1669.11 |
| count | 64 | accelerated | 898.81 | 144.27 | 174.11 | 3304.8 | 573.65 | 552.13 | 1125.78 |
| immediate | 8 | Java | 124.46 | 85.35 | 94.03 | 3307.09 | 4070.52 | 0.57 | 4071.09 |
| immediate | 8 | accelerated | 133.51 | 75.09 | 81.4 | 3306.42 | 3138.01 | 627.96 | 3765.97 |
| immediate | 64 | Java | 313.16 | 291.97 | 330.83 | 3310.61 | 3313.52 | 0.57 | 3314.09 |
| immediate | 64 | accelerated | 335.09 | 254.31 | 285.04 | 3310.1 | 2359.31 | 630.51 | 2989.82 |
| paced | 8 | Java | 99.46 | 87.93 | 106.17 | 3311.88 | 4061.7 | 0.57 | 4062.27 |
| paced | 8 | accelerated | 96.48 | 96.32 | 110.17 | 3311.13 | 3121.91 | 619.05 | 3740.96 |
| paced | 64 | Java | 277.98 | 296.1 | 334.52 | 3312.64 | 3430.88 | 0.57 | 3431.45 |
| paced | 64 | accelerated | 280.26 | 298.43 | 355.4 | 3312.19 | 2520.26 | 604.4 | 3124.66 |

### Security, current plugin

[Timings](results/tls-base-bench.jsonl) · [Allocations](results/tls-base-alloc.jsonl)

| Shape | Clients | Read mode | req/s | p95 ms | p99 ms | Peak MiB | JVM KiB | Native KiB | Total KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| count | 8 | Java | 207.62 | 83.83 | 136.34 | 3490.67 | 2104.65 | 0.01 | 2104.66 |
| count | 8 | accelerated | 281.21 | 51.33 | 57.61 | 3489.0 | 1741.54 | 316.91 | 2058.44 |
| count | 64 | Java | 394.17 | 268.96 | 296.68 | 3492.27 | 1895.94 | 0.0 | 1895.94 |
| count | 64 | accelerated | 405.2 | 254.2 | 272.32 | 3491.38 | 1539.17 | 316.91 | 1856.08 |
| immediate | 8 | Java | 96.3 | 120.54 | 143.53 | 3494.72 | 8503.16 | 0.57 | 8503.72 |
| immediate | 8 | accelerated | 100.73 | 107.68 | 131.0 | 3493.73 | 8329.69 | 671.2 | 9000.89 |
| immediate | 64 | Java | 169.12 | 563.84 | 662.83 | 3497.84 | 7620.95 | 0.57 | 7621.52 |
| immediate | 64 | accelerated | 140.54 | 738.93 | 888.0 | 3497.21 | 7425.99 | 652.69 | 8078.68 |
| paced | 8 | Java | 77.96 | 140.94 | 160.32 | 3508.88 | 8582.06 | 0.57 | 8582.63 |
| paced | 8 | accelerated | 81.39 | 117.96 | 137.83 | 3498.49 | 8385.81 | 659.08 | 9044.88 |
| paced | 64 | Java | 193.92 | 463.81 | 523.57 | 3509.8 | 7693.55 | 0.57 | 7694.12 |
| paced | 64 | accelerated | 173.39 | 521.32 | 648.23 | 3509.54 | 7467.65 | 664.18 | 8131.83 |

### Security, direct output plus scratch reuse

[Timings](results/tls-pair-sink-reuse-bench.jsonl) · [Allocations](results/tls-pair-sink-reuse-alloc.jsonl)

| Shape | Clients | Read mode | req/s | p95 ms | p99 ms | Peak MiB | JVM KiB | Native KiB | Total KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| count | 8 | Java | 225.11 | 78.31 | 105.68 | 3478.25 | 2160.14 | 0.0 | 2160.14 |
| count | 8 | accelerated | 258.98 | 55.91 | 74.33 | 3477.56 | 1748.74 | 316.91 | 2065.65 |
| count | 64 | Java | 431.63 | 250.2 | 348.01 | 3479.21 | 1902.75 | 0.0 | 1902.75 |
| count | 64 | accelerated | 439.69 | 241.96 | 286.38 | 3478.69 | 1543.99 | 316.91 | 1860.89 |
| immediate | 8 | Java | 95.0 | 126.09 | 152.01 | 3486.92 | 8516.99 | 0.57 | 8517.56 |
| immediate | 8 | accelerated | 76.45 | 166.42 | 201.89 | 3480.74 | 8304.31 | 646.49 | 8950.8 |
| immediate | 64 | Java | 179.49 | 509.02 | 554.51 | 3488.06 | 7530.14 | 0.57 | 7530.71 |
| immediate | 64 | accelerated | 130.97 | 833.05 | 953.78 | 3487.42 | 7575.91 | 627.98 | 8203.89 |
| paced | 8 | Java | 72.59 | 164.09 | 188.59 | 3489.4 | 8527.47 | 0.57 | 8528.04 |
| paced | 8 | accelerated | 73.05 | 156.21 | 192.92 | 3488.55 | 8371.25 | 643.3 | 9014.56 |
| paced | 64 | Java | 168.09 | 595.78 | 709.48 | 3490.18 | 7755.59 | 0.57 | 7756.16 |
| paced | 64 | accelerated | 158.56 | 641.41 | 712.56 | 3489.76 | 7538.36 | 642.66 | 8181.03 |

### Security, repeated unpooled control with property set to false

[Timings](results/tls-base-pool-bench.jsonl) · [Allocations](results/tls-base-pool-alloc.jsonl)

| Shape | Clients | Read mode | req/s | p95 ms | p99 ms | Peak MiB | JVM KiB | Native KiB | Total KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| count | 8 | Java | 197.28 | 93.72 | 111.42 | 3502.24 | 2050.04 | 0.0 | 2050.04 |
| count | 8 | accelerated | 300.45 | 53.67 | 67.86 | 3501.66 | 1743.98 | 316.91 | 2060.89 |
| count | 64 | Java | 511.09 | 217.63 | 266.53 | 3504.07 | 1882.96 | 0.0 | 1882.96 |
| count | 64 | accelerated | 470.73 | 262.86 | 357.6 | 3503.14 | 1494.01 | 316.91 | 1810.91 |
| immediate | 8 | Java | 105.33 | 117.14 | 145.23 | 3510.06 | 8509.78 | 0.57 | 8510.35 |
| immediate | 8 | accelerated | 106.28 | 107.33 | 130.26 | 3505.8 | 8309.84 | 658.43 | 8968.27 |
| immediate | 64 | Java | 175.44 | 640.37 | 766.04 | 3511.45 | 7566.04 | 0.57 | 7566.61 |
| immediate | 64 | accelerated | 177.72 | 549.1 | 599.87 | 3510.72 | 7391.14 | 664.18 | 8055.32 |
| paced | 8 | Java | 84.56 | 119.65 | 144.17 | 3512.87 | 8526.93 | 0.57 | 8527.5 |
| paced | 8 | accelerated | 86.96 | 110.69 | 126.29 | 3512.07 | 8308.31 | 662.27 | 8970.57 |
| paced | 64 | Java | 212.35 | 423.22 | 481.09 | 3514.08 | 7628.4 | 0.57 | 7628.96 |
| paced | 64 | accelerated | 206.1 | 414.85 | 479.34 | 3513.74 | 7445.8 | 651.41 | 8097.22 |

### Security, 1,280 MiB heaps, forced unpooled

[Timings](results/tls-pair-large-forced-bench.jsonl) · [Allocations](results/tls-pair-large-forced-alloc.jsonl)

| Shape | Clients | Read mode | req/s | p95 ms | p99 ms | Peak MiB | JVM KiB | Native KiB | Total KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| immediate | 64 | Java | 90.28 | 1192.65 | 1356.25 | 5034.89 | 7672.53 | 0.57 | 7673.1 |
| immediate | 64 | accelerated | 99.58 | 964.92 | 1136.92 | 5027.92 | 7537.71 | 655.88 | 8193.59 |
| paced | 64 | Java | 117.27 | 705.85 | 780.05 | 5044.21 | 7607.7 | 0.57 | 7608.26 |
| paced | 64 | accelerated | 104.8 | 844.88 | 981.23 | 5037.21 | 7408.53 | 659.71 | 8068.24 |

### Security, 1,280 MiB heaps, verified pooled

[Timings](results/tls-pair-large-auto-bench.jsonl) · [Allocations](results/tls-pair-large-auto-alloc.jsonl)

| Shape | Clients | Read mode | req/s | p95 ms | p99 ms | Peak MiB | JVM KiB | Native KiB | Total KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| immediate | 64 | Java | 110.72 | 1064.39 | 1194.72 | 5040.31 | 4618.08 | 0.57 | 4618.65 |
| immediate | 64 | accelerated | 137.74 | 694.17 | 840.4 | 5035.12 | 4434.35 | 657.16 | 5091.51 |
| paced | 64 | Java | 158.24 | 563.02 | 621.03 | 5054.31 | 4605.95 | 0.57 | 4606.51 |
| paced | 64 | accelerated | 144.43 | 632.91 | 783.84 | 5050.84 | 4405.01 | 663.54 | 5068.55 |

### Security, 1,280 MiB heaps, verified pooled with direct output and scratch reuse

[Timings](results/tls-pair-large-auto-sink-reuse-bench.jsonl) · [Allocations](results/tls-pair-large-auto-sink-reuse-alloc.jsonl)

| Shape | Clients | Read mode | req/s | p95 ms | p99 ms | Peak MiB | JVM KiB | Native KiB | Total KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| immediate | 64 | Java | 111.23 | 1027.6 | 1146.9 | 5052.53 | 4659.83 | 0.57 | 4660.4 |
| immediate | 64 | accelerated | 133.76 | 736.57 | 817.8 | 5049.99 | 4495.8 | 625.43 | 5121.22 |
| paced | 64 | Java | 159.11 | 605.79 | 713.06 | 5065.79 | 4627.34 | 0.57 | 4627.91 |
| paced | 64 | accelerated | 150.59 | 571.99 | 645.93 | 5062.73 | 4363.68 | 631.81 | 4995.49 |

## Reproduction notes

These probes assume a disposable Linux shell sandbox. Keep all raw recordings inside it. JFR may contain process environment variables. Export only the aggregated tables and profiles. A calibrated profiling run should keep the recording window separate from the measurements.

- Use the pinned Rust toolchain, OpenSearch 3.9 distribution with its JDK 25, matching plugin resources, custom codecs and the compile dependencies from scripts/opensearch-dist.sh. The data directory is a throwaway path, never a running cluster.
- Stage this checkout under /tmp/hot/repo and the experiment files in /tmp/hot. Set PATH for the JDK and toolchain. Keep a private env28.sh with distinct disposable PRESSURE_ADMIN_PASSWORD and PRESSURE_READER_PASSWORD exports.
- From the sandbox checkout, build the reference before applying the sink overlay. The build script validates exact replacement anchors and restores the source in a finally block. Its target library is an allocation probe after that step. Only use the copied libraries in the commands below.

```sh
cd /tmp/hot/repo
cargo build --locked --release -p lucene-ffi --no-default-features --features crypto,mimalloc
cp target/release/liblucene_ffi.so ../base28.so
python3 ../build_sink.py
python3 benchmarks/native-node/distributed_probe.py ../basealloc28.so
cd ..
rustc -C target-cpu=x86-64-v3 -O --edition=2021 repo/crates/lucene-util/tools/search_kernels.rs -o kernels28
mkdir -p results
./kernels28 >results/kernels28.csv
```

Use the bundled lib, modules, plugins and jdk directories under /tmp/hot. Compile all plugin Java sources into classes28. Put the pinned shared dependencies in plugins/accelerated-search. Use the same jars for the overlay class path. The two staged distributions dist28 and secure28 need their own disposable local encryption keys, no index data, and the plugin jar resources with the contents of classes28 plus the overlay class files. Only secure28 has the Security plugin installed. The launcher configures demo security on loopback. It uses the same data directory across read modes in each configuration.

```sh
src=repo/opensearch-plugin/src/main/java/org/lucenerust/opensearch
cp28='classes28:lib/*:modules/lang-painless/*:plugins/opensearch-security/opensearch-rest-client-3.9.0.jar:plugins/accelerated-search/*'
python3 java_overlay.py "$src" overlay28
javac -proc:none -cp "$cp28" -d overlay28 overlay28/*.java
javac -proc:none -cp "$cp28" -d checks28 StageBench.java ReadProfile.java
bash run.sh micro
bash native_profile.sh
bash run.sh node tls base setup
bash run.sh prepare secure28
bash run.sh node tls profile bench
python3 flame.py results/tls-profile.folded >results/profile.html
bash run.sh node plain base setup
bash run.sh prepare dist28
for config in tls plain; do
  for variant in base pair-sink-reuse; do
    bash run.sh node "$config" "$variant" bench
    bash run.sh node "$config" "$variant" alloc
  done
done
for variant in base-pool pair-large-forced pair-large-auto pair-large-auto-sink-reuse; do
  bash run.sh node tls "$variant" bench
  bash run.sh node tls "$variant" alloc
done
python3 report.py results
```

The native profiling script uses the Debian sandbox's libtinfo dependency to run perf. Adjust that library name if needed on another platform. CPU-clock sampling worked, but the guest did not expose cycles, instructions or cache misses. The standalone random-source fetch profile includes JVM startup and JIT, so the symbol percentages in [base](results/base.perf.txt) and [sink](results/sink.perf.txt) are directional. The recorded baseline lost 109 samples. The sampled library frames include visit_run, visitor dispatch, document encoding and batch entry. They do not justify a claim that decompression dominates distributed search.
