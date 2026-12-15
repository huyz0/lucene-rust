# Where accelerated search gains and loses throughput

The [cloud fetch follow-up](cloud/README.md) explains why single-shard searches still made one native read per hit and measures deferred batching. The earlier results below are unchanged.

**The 100-hit advantage largely disappears between the Java bridge and the secured OpenSearch search action.** At 64 clients, standalone Rust achieved 4.27× the throughput of Java Lucene with sequential reads. The FFM path retained 2.84×. Enhanced OpenSearch achieved 0.98× stock in process, 0.83× over HTTPS and 0.90× over gRPC. The in-process interval is wide, so the data supports no reliable win there.

**Exact Boolean counts have a different problem.** With the native segment query cache disabled, the standalone reader achieved 0.90× Java at one client and 0.98× at 64. There is no 2× advantage to preserve on this query. The enhanced OpenSearch count ratio fell to 0.60× at 64 clients before client transport, losing all five paired comparisons. The 95% paired interval was 0.53–0.67. Replacing client transport cannot by itself explain that result.

See the [secured fetch follow-up](secured-fetch/README.md) for the separate experiment that changes only stored-field access. The original comparisons below used Java fetch on the secured standard engine.

## Paired throughput relative to Java

Higher is better. Page results at layers 1 and 2 use the extra sequential Java control matched by fork number. It ran later and was outside the original randomized blocks. Counts use the original Lucene control. OpenSearch rows use enhanced versus stock. See [all original comparisons](comparison.csv), [additional controls](controls.csv), [warmup diagnostics](stability.csv) and [collector diagnostics](diagnostic.csv).

| Workload | Boundary | 1 | 8 | 32 | 64 |
|---|---|---:|---:|---:|---:|
| Count | Standalone | 0.90× | 0.79× | 0.89× | 0.98× |
| Count | FFM | 0.86× | 0.86× | 0.88× | 0.87× |
| Count | NodeClient | 0.73× | 0.74× | 0.64× | 0.60× |
| Count | HTTPS | 0.64× | 0.93× | 0.80× | 0.85× |
| Count | gRPC | 0.59× | 0.65× | 0.79× | 0.61× |
| 100 hits | Standalone | 4.48× | 4.28× | 3.96× | 4.27× |
| 100 hits | FFM | 3.28× | 2.89× | 2.95× | 2.84× |
| 100 hits | NodeClient | 0.97× | 0.70× | 0.86× | 0.98× |
| 100 hits | HTTPS | 1.09× | 0.98× | 0.71× | 0.83× |
| 100 hits | gRPC | 1.02× | 0.89× | 0.85× | 0.90× |

## Why the gap changes

1. **Cache parity changed the count result.** An excluded short test produced over 2 million standalone Rust counts/s at eight clients with its segment cache on while Lucene caching was off. Disabling both removed that apparent advantage. The index stays warm in memory in every arm.
2. **Stored-field access changes the Java baseline.** Stock Lucene's ordinary per-hit reads achieved a median 5,331 pages/s at 64 clients. A second control using getMergeInstance(), the mechanism in OpenSearch's sequential reader, achieved 12,594. Both validate the same documents. The original 9.84× standalone speedup becomes 4.27×. In a separate single-process diagnostic, changing the Java collector to a lower threshold plus a separate exact count did not materially improve single-client ranking (172 vs 170 µs). With ordinary reads, adding stored fields increased Java mean time from 172 to 1,224 µs. Standalone Rust went from 6.5 to 114 µs and FFM from 8.7 to 145 µs. These differences include materialization and are from separate timing windows.
3. **The bridge costs more than a function call.** At 64 clients the standalone page median was 59,446 requests/s versus 39,210 through FFM. The latter decodes a query, manages native scopes and turns batched bytes into Java documents. The measurements do not isolate the cost of the calling convention.
4. **The secured node changes the work again.** All 2,174,546 enhanced and 2,021,372 standard query executions in measurement cells, including their per-cell warmups, matched the native counters. Both recorded zero native fetches. The standard index and Security wrapper leave stored-field fetch in Java. Consequently the best standalone optimization is absent at the node. Search context creation, security processing and scheduling also enter here. Their individual contributions require separate instrumentation.
5. **The protocol affects tails.** At 64 clients HTTPS page p99 rose from 55.85 ms to 74.21 ms. gRPC page p99 went from 29.88 ms to 28.38 ms. The paired throughput intervals were 0.71–0.97 for HTTPS pages and 0.61–1.23 for gRPC pages. The two-CPU client and short trials limit any conclusion about the network itself.

The primary matrix contains 24,337,932 timed operations in 480 cells. Two original standard-plugin forks reached the 120-second warmup cap above tolerance. Fresh repeats met the threshold in 120 and 150 seconds. The primary table retains the originals. The standard_with_repeats rows replace only those two sessions for a sensitivity check. No enhanced or stock session missed the warmup criterion. This is not a release pass.

**Next experiment.** Preserve the Security reader and repeat with an accelerated engine that can supply native stored fields under that reader. Verify actual fetch counters, ordering, DLS, FLS and masked output before measuring. Separately profile the Boolean count with caches off at the reader, query encoding and shard-action boundaries. Treat the sequential Lucene control as the page baseline.

## What was timed

The benchmark used a fresh sbx with 8 virtual CPUs, 12 GiB of memory and no mounted checkout. Stock OpenSearch 3.9.0 created one 65,536-document, single-shard, unreplicated index. The test force-merged it to one segment, blocked writes, flushed it and stopped the node. The [segment manifest](segments.json) covers the three Lucene data files, totaling 67,246,233 bytes. All core readers opened that fixture. Every new node got a cold copy of the same stopped data directory. The runner compared each segment's SHA-256 hashes at startup and shutdown. Commit generations, locks, translogs and cluster metadata are outside the segment hash comparison. Warm file pages are intentional.

* Count uses two required filters, tag equal to a and price below 32,768. It must return exactly 4,680 hits.
* Page uses match_all, exact total 65,536 and 100 hits in internal document order, each with a 1,024-character synthetic payload. No concurrent writes or merges. For either query the engine, FFM and Java code check the exact total on every request. The page paths check IDs, contents or both. Network clients compare all 100 sources with the fixture on the first response per worker, then check totals and hit counts. The native executable verifies the stored source bytes on startup.

| Layer | Java arm | Accelerated arm | Boundary |
|---|---|---|---|
| 1 | Lucene IndexSearcher, exact top-score collector | Standalone lucene-engine with a predecoded query and mimalloc | Query and stored fields. Rust returns document blobs. Java creates Document objects. |
| 2 | Same Java control | JVM calls the worktree library via FFM and replays stored fields for Java | Includes query decoding, memory scopes and batched fetch. Java receives Documents. |
| 3 | Stock OpenSearch NodeClient | Original and current accelerated plugins | The benchmark plugin runs synchronous NodeClient searches under the authenticated reader's context. The outer REST call is outside timing. |
| 4 | Stock HTTPS or gRPC | Same Java endpoints with each accelerated plugin | HTTPS negotiated HTTP/2. Unary gRPC used TLS. Both clients check hostname and CA. |

The standard arm uses Java classes from 20979b9e2 with the legacy direct shortcut disabled. The enhanced arm uses the coordinator worktree. Both use the same release native library. The JDK 25 Java controls use Lucene 10.5.1 from this OpenSearch distribution with the vector module enabled. Native target CPU is x86-64-v3. There were no query-result or request caches. Native cache budget, Lucene's QueryCache and OpenSearch query-cache settings were explicitly disabled. Runs with the default native segment cache were excluded.

The original stock index uses OpenSearch's standard engine. Security owns the reader wrapper on this configuration. The secured runs authenticate a read-only user with index read access, without document filters, field exclusions or masking. This keeps visible documents and fields identical to the raw readers. Accelerated query counters must match every request including worker warmups, with zero accelerated errors. Fetch counters distinguish the hybrid path. No inter-node replication, distributed fan-out, TLS relay, old direct shortcut, slow readers or multi-segment workloads are represented.

## Measurement and interpretation

Five randomized blocks each start six fresh processes or node sessions. The seed is 341219. Each session gets 60–120 seconds of mixed traffic at eight clients in 30-second windows. The median absolute change across workload rates must drop to 12% or below to stop early. The ceiling limits time spent warming a noisy host. Each shuffled measurement cell uses 600 ms of worker warmup, a start barrier, four seconds of closed-loop requests and a drain. Clients are 1, 8, 32 and 64. The engine and node run on CPUs 0–5. The external Java client runs on 6–7. No two benchmark arms run together. CPU affinity does not reserve physical host CPUs.

[Comparison CSV](comparison.csv) reports medians across five forks for throughput, mean latency and each tail percentile. The speed ratio uses the geometric mean of the five within-block accelerated/Java throughput ratios. Its descriptive 95% interval resamples whole paired blocks with replacement, enumerating all 3,125 draws. With only five blocks, host drift can still dominate. A ratio above one means higher accelerated throughput. A ratio is not a ratio of the displayed medians. The raw CSVs retain every timed and warmup batch. No cells were dropped as outliers.

The client validates the response outside recorded request latency but inside closed-loop throughput. HTTPS reads the body before the latency clock stops, then parses JSON. The gRPC stub decodes protobuf within the clock. Compare each protocol against its own control. Aggregate throughput is also sensitive to the two client CPUs. At 32 and 64 clients, oversubscription and queueing matter. These are closed-loop measurements, not arrival-rate SLOs.

In raw CSVs, elapsed_ns and sum_ns belong to measured operations. process_ns is Java process CPU during the timed cell (client CPU at the wire layer and -1 for standalone Rust). cpu_ns is a coarser external process sample including per-cell setup, warmup, diagnostics and teardown inside the call. rss_kb is a post-cell snapshot. Neither counter establishes a per-phase allocation or peak memory result. Cross-layer differences include different representations and execution plans. Do not treat them as an isolated cost of a single FFM transition or of TLS.

## Reproduction

1. Use a disposable sbx with the same [attribution staging layout](../attribution/README.md). Stage stock OpenSearch and the plugin packaging skeleton separately. Compile the Java trees, create the homes via homes.sh and build the clean release base32.so. Use the Rust release dependencies produced by that build. Skip all profiling instrumentation. Use the original stock-sec config before any fixture creation.
2. Copy this folder's sources and scripts to /tmp/hot. Set the pinned Rust toolchain and JDK on PATH, source env32.sh and set PYTHONPATH to the staged native-node and e2e directories. The harness assumes loopback and eight available virtual CPUs. The benchmark plugin is exclusive to this disposable fixture. It must never be installed on a shared or production cluster.
3. Run the commands below sequentially. Use a new measurements directory for a fresh trial. Completed CSVs are skipped when resuming an interruption. Copy out only aggregate CSVs, the measurements and sensitivity folders, and segments.json. Remove the disposable sbx afterwards.

```bash
bash install.sh
bash prepare-layers.sh
bash run-layers.sh lucene engine ffm stock standard enhanced
bash run-layers.sh
python3 analyze.py
python3 diagnostic.py
python3 measure_diagnostic.py
python3 sensitivity.py
python3 controls.py
```
