# Search phase attribution

## Decision

Keep Java transport. Focus on field filtering, hit materialization and response movement before another round of query-kernel tuning. The full stack still misses the release criterion of improvement on every workload and metric. These results are a single-host experiment, not a production capacity estimate.

**The current enhanced path spent 1.483 ms of 22.656 ms of server CPU per 256-hit secured page in measured native calls (6.55%).** Of that, 1.222 ms was query execution and 0.191 ms was stored document fetch. The other 21.173 ms includes Java, the JVM, unmeasured native work and background threads. Halving the remaining measured native CPU with all other costs fixed would save about 0.74 ms of CPU, or 3.3%. That is neither an estimate of stock Lucene's share nor a prediction of latency under queueing.

### OpenSearch default HTTP send buffer, 64 clients

CPU is aggregate clean server process CPU per request. Measurements in the two rightmost columns comes from separate probes. Allocations include JVM and native allocation requests. Copies include only observed byte transfers. MB are decimal.

| Topology and request | Mode | Requests/s | Mean ms | p95 ms | p99 ms | CPU ms | Allocated MB | Copied MB |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Local count | Stock | 2,070 | 23.4 | 38.7 | 46.5 | 2.27 | 0.357 | 0.088 |
| Local count | Standard | 2,378 | 20.4 | 40.3 | 50.0 | 1.91 | 0.224 | 0.443 |
| Local count | Legacy direct | 2,885 | 16.9 | 34.5 | 44.9 | 1.45 | 0.176 | 0.442 |
| Local 100 hits | Stock | 1,279 | 39.1 | 97.1 | 112.4 | 1.99 | 0.484 | 0.537 |
| Local 100 hits | Standard | 1,197 | 40.4 | 94.2 | 140.2 | 2.46 | 0.725 | 0.797 |
| Local 100 hits | Legacy direct | 1,155 | 41.0 | 107.5 | 146.7 | 2.07 | 1.460 | 0.664 |
| Secured count | Stock | 604 | 96.9 | 155.2 | 169.4 | 8.83 | 1.087 | 0.113 |
| Secured count | Standard | 697 | 84.1 | 116.6 | 146.5 | 7.58 | 1.383 | 0.727 |
| Secured count | Enhanced | 644 | 90.7 | 137.6 | 160.9 | 8.20 | 1.016 | 0.727 |
| Secured 256 hits | Stock | 208 | 264.5 | 414.2 | 464.8 | 22.42 | 4.414 | 2.967 |
| Secured 256 hits | Standard | 190 | 307.4 | 436.4 | 456.5 | 25.51 | 5.659 | 3.441 |
| Secured 256 hits | Enhanced | 216 | 272.7 | 401.2 | 449.1 | 22.38 | 4.636 | 3.468 |
| Secured slow reader | Stock | 212 | 277.9 | 394.0 | 427.4 | 21.13 | 4.398 | 2.968 |
| Secured slow reader | Standard | 194 | 301.3 | 447.0 | 493.2 | 23.91 | 5.664 | 3.468 |
| Secured slow reader | Enhanced | 228 | 260.3 | 355.3 | 377.4 | 18.83 | 4.627 | 3.467 |

### Where the cost went

1. **Delivery can dominate a small local request.** For one client fetching 256 hits, stock spent 88.2 ms on average after headers with a forced 16 KiB send buffer and about 0.2 ms with the default. The standard accelerated numbers were 87.9 and 0.2 ms. Do not use the constrained run as the ordinary baseline. The arms ran at different times and the second used already-built indexes.
2. **Most secured page latency occurs before headers.** With 64 clients the enhanced path took 260.6 ms to headers, then 12.1 ms to drain the body. OpenSearch reported 238.8 ms took. These intervals overlap. Multiple workers and shards explain why aggregate CPU and elapsed latency are not interchangeable.
3. **The plugin saved calls and allocations.** Standard made 256 individual native document reads per secured page. Enhanced made nine batches and one individual read. Native fetch allocations dropped from roughly 888 to 306 kB. JVM reader setup allocations dropped from 419 to 47 kB. Total allocation fell 18% versus standard, but remained 5% above stock.
4. **Copy volume barely moved.** Enhanced transferred 2.20 MB via observed Java byte-array copies, 0.31 MB via memory segments and 0.96 MB via native copy calls per approximately 314 kB response. Transport alone accounted for about 970 kB of observed Java array copies, TLS 559 kB and JSON output 332 kB. Stock also uses memory segments. Counting more bytes in one engine can reflect differences in observation coverage.
5. **The detailed agent changes the workload.** Enhanced secured page CPU rose from 22.38 ms clean to 82.11 ms instrumented. Security field methods alone entered the probe about 26,681 times and transport about 17,588 times per request. The field category recorded 1.925 MB of JVM allocation, with another 0.334 MB in general Security checks. Use this for allocation and call-site prioritization. Do not read the instrumented CPU distribution as a clean percentage. Timer resolution and subtraction around frequent nested calls also produce some individual CPU estimates above their elapsed time. Do not infer phase wait time by subtracting these columns.
6. **The old direct shortcut has a sharp boundary.** The 100-hit local page was confirmed by direct_searches and made 100 native document calls. The 256-hit local case exceeded the legacy window of 100. Every measured request then used normal shard execution. Its direct-enabled row is a fallback control.

### What to test next

First measure the allocations below the Security field visitor and the repeated handling of source bytes between fetch, hit creation, serialization and TLS. Keep the wrapper in place. Then test whether the same source buffer can be safely retained or forwarded at a plugin-owned boundary with explicit lifetime and breaker accounting. Recheck with randomized order, more forks and longer trials before claiming wins. The count regression against standard and the old direct path's high allocation on 100 hits are separate investigations.

### Data and checks

[Default summary](default/summary.csv) · [Default phases by node](default/phases.csv) · [Default native functions](default/functions.csv) · [Native CPU cross-check](native/cpu.csv) · [Forced-buffer summary](results/summary.csv) · [Forced-buffer phases](results/phases.csv)

Two buffer settings each have 63 matched timing/profile cases. Each pass contains 10,752 calls, plus a separate 7,168-call native-only pass across 42 cases. That totals 50,176 measured requests, excluding warmups and abandoned or rejected trials. One empty native snapshot in an early trial failed validation. The harness now retries changing or truncated snapshots. The affected run was repeated. Every non-stock profiled case checks the expected count of native searches.

The independent native-only run uses default socket settings and drops the Java method agent. It retains native function timers, allocation counting and linker wrappers. Process CPU in that comparison comes from Linux ticks. The residual includes runtime overhead and anything outside the measured native calls. Stock rows use clean data. No claim of exact all-Java CPU, all machine copies or a per-request distributed critical path follows from these counters.

## Run design

This benchmark lives in a disposable Linux sbx. There are two comparisons because there is no legacy direct mode on a secured cluster.

| Topology | Stock | Standard | Direct or replacement |
|---|---|---|---|
| Local | OpenSearch with no accelerated plugin | Java plugin from 20979b9e2 with legacy direct disabled | Same plugin and same physical index with the legacy direct setting enabled |
| Secured | OpenSearch without the accelerated plugin | 20979b9e2 Java plugin with legacy direct disabled | Current worktree's enhanced shard execution through the standard search action |

All accelerated variants run the same worktree native library. This compares Java integration paths against the same Rust implementation. It is not a comparison with a historical Rust binary. Stock uses the standard engine, and plugin cases use accelerated indexing, query and fetch. The OpenSearch 3.9.0 distribution uses its bundled JDK 25, standard modules and custom codecs. The secured topology adds the bundled Security plugin. Other optional plugins are excluded from all three builds. No OpenSearch source, production settings defaults or network implementation were changed.

Local uses one node, one primary and no replicas, without Security. Secured uses a coordinator and two data nodes, four primary shards and one replica. Clients use TLS and a read-only user subject to DLS (n below 32768), FLS (secret hidden) and private_id masking. The legacy shortcut is ineligible with Security or multiple shards. It also lacks normal task and cancellation guarantees. Do not infer a production improvement by comparing local direct with distributed stock.

Each case uses 65,536 deterministic documents, 2,048 documents per bulk request, a refresh every 8,192 documents, a 1 KiB payload per document, query and request caches disabled, response compression disabled and a 1,280 MiB heap per process. Independently built indexes can have different segment layouts. Requests use a consistent routing preference. The count combines a tag filter and a numeric range. Page asks for 100 local or 256 secured hits sorted by n with exact totals. The large local case requests 256 hits to verify fallback. Paced reads the same regular page in 16 KiB chunks with 1 ms pauses between reads. The client checks successful shards, totals, hit order, source data and restricted field visibility. Each group of measured requests must match the intended direct or accelerated shard counter, except stock where no plugin is installed.

Clients are closed-loop with persistent HTTP connections, 1, 8 and 64 concurrent workers. Each cell warms each connection for at least two operations and at least 96 requests overall. There are 128 measured requests at 1 and 8 clients and 256 at 64. A worker validates each response after its response timer stops and before its next call. Client CPU, Python scheduling and loopback contention can limit throughput. Each cell has a single timing pass, so p99 and small differences are directional. The forced-buffer local order was direct, standard, stock. The default local order was stock, standard, direct. Both secured arms ran stock, standard, enhanced. Build and run order, caches, JIT and JVM restarts confound comparisons.

## How to read the counters

[Summary](results/summary.csv) has one row per matched timing and profile case. [Phases](results/phases.csv) includes role-specific and cluster-wide totals divided by submitted HTTP calls. [Native functions](results/functions.csv) gives each observed FFI symbol by node. All phase rows use microseconds and bytes per HTTP call. Add either the cluster rows or individual nodes, never both. Files ending in timing.jsonl and profile.jsonl contain the inputs.

* **Clean run.** There is no attribution agent or allocation probe. Throughput covers the first synchronized start through the last body read. Client wall time includes the request through receipt of the full response. Headers includes the upload through reading the response headers. Body is the subsequent drain. OpenSearch took is an integer from the response and has different boundaries in direct mode. CPU is the sum of Linux process user and system ticks, including JIT and GC. Short cells have coarse CPU resolution.
* **Profile run.** A test-only Java agent instruments classes in memory. The stock distribution is not repackaged. The agent uses per-thread CPU and allocated byte counters, plus System.nanoTime. Synchronous child intervals are subtracted from their parent. Categories come from class and method names in Agent.java. Uninstrumented work is charged to the nearest measured caller or left unattributed. Java CPU cannot be interpreted as pure Java instructions. The JVM executes native helpers too. Whole-process CPU and heap allocation come from management counters. They include background work and the probes.
* **Rust.** The allocation build counts allocation and reallocation requests using the same allocator as the clean build. Per-thread Linux CPU and monotonic wall counters surround the outermost instrumented FFI entry. These intervals include synchronous helpers, C libraries and any callbacks. Independent worker threads are outside those CPU scopes. Allocations outside a measured FFI interval appear under unscoped. Native query rows combine decoding, traversal, scoring and collection inside the call.
* **Overlap.** A Java downcall is a separate envelope around selected plugin method-handle calls. It overlaps Rust time and must not be added to it. Residual CPU is process CPU minus measured JVM scopes (excluding downcall) and native CPU. It includes uninstrumented work, background threads, JVM runtime and probe costs. The scopes are not perfectly synchronized. Per-thread elapsed time includes descheduling and blocking. It can exceed response latency when shards overlap. Client wall time is the end-to-end measurement. No percentage of client time is inferred from summed thread elapsed time.
* **Queues.** The agent pairs submission to the OpenSearch executor with entry into known runnable wrappers by object identity. It reports elapsed time until run, not execution CPU. Unmatched wrapper types and tasks crossing a sample boundary mean incomplete coverage. Compare matched tasks with submitted tasks. Queue rows overlap other elapsed intervals.
* **Copies.** Java records explicit byte-array System.arraycopy at selected application call sites and MemorySegment.copy lengths, with array elements scaled by the layout size. Native counters use linker wrapping of calls to memcpy and memmove inside measured FFI work. They measure repeated copies each time. These are observed transfer volumes, not all memory traffic. JIT or compiler-inlined copies, direct writes, non-array buffer paths, some compression/TLS operations, kernel and network copies can be missing. Zero means no observed call. Payload size, allocation and copied bytes are different quantities.
* **Uncertainty.** Each measurement uses a before and after counter snapshot. The snapshot interval can include an extra stats request per plugin node, plus sampling, authorization, and background work. Timing and profile results are separate because clock calls, byte counting and altered JIT decisions can materially affect performance. The profile slowdown column shows that effect. Do not scale individual probe costs to force a clean latency breakdown.

## Reproduction

Run inside a fresh isolated sbx at /tmp/hot with six CPUs, 12 GiB RAM, gcc, Python 3, the pinned Rust toolchain and OpenSearch 3.9.0. Keep all demo credentials, indexes, logs and raw process snapshots inside the sandbox.

1. Stage the worktree under repo and the Java tree from git archive 20979b9e2 under head. Stage the distribution's agent, bin, config, jdk, lib, modules and plugins directories in the current directory. Include the security and custom-codecs plugins and a compatible accelerated-search plugin packaging skeleton with its dependency jars. Put the shared compile-time jars in shared. Start with the stock distribution's original configuration and no keystore or demo credentials.
2. Copy this directory's scripts and sources to the staging directory. Put the bundled JDK and pinned Rust toolchain on PATH. Run bash agent.sh and bash check.sh. The checks exercise nested and exceptional exits, copy lengths and nested native scopes. Run bash prepare.sh to compile Java classes and build clean and profiling libraries. The Rust probe script edits only the temporary copy under /tmp/hot/repo and restores the original bytes.
3. Run bash run.sh. To retry a cell group use bash run.sh standard sec profile, substituting the relevant variant, topology and pass. The launcher uses fixed loopback ports and checks them before starting. It uses the same generated demo credentials across the secured variants. The results32 directory contains only aggregate measurements. Never export the environment file or JVM logs.
4. Run DEFAULT_BUFFER=1 bash run.sh to repeat both passes without forcing the socket buffer. With DEFAULT_BUFFER=1 exported, run bash run.sh VARIANT TOPOLOGY native for standard and direct on local, standard and enhanced on sec.
5. Copy only the JSONL files from results32, default32 and native32 into results, default and native respectively beside summarize.py. Run python3 summarize.py results, python3 summarize.py default and python3 control.py. Stop and remove the disposable sbx once the results are verified.
