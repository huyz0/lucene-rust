# Distributed search under backpressure

See the [follow-up measurements](fetch-batch.md) for bounded fetch batches and the Security plugin.

**Release blocked.** At 64 slow clients accelerated fetch handled 293.5 requests/s versus 304.2 on Java. It allocated 3,988 versus 3,522 KiB per request. Count throughput increased at every tested concurrency. The 64-client count p95 and the slow-reader results do not meet the strict release criterion.

## Failover and cleanup

The plugin keeps OpenSearch's search action, transport, task hierarchy and selection of alternate shard copies. It does not replay searches at the client or create a second retry loop. The new scope setup unwinds unfinished registrations on exceptions. The plugin exposes active registrations in off_heap_memory.active_scopes. The native cancellation counter previously missed the cross-thread cancellation path. It now advances once per scope when a worker sees cancellation at a checkpoint.

* [In-flight retry](replica-proof.json) sent a single strict HTTP request preferring the node holding all four primary shards. The test observed its four child tasks there, killed that disposable JVM, then validated 65,536 matches and 30,000 ordered buckets with unit counts. The surviving node executed four accelerated shard searches. The response completed 448 ms after the stop request. The test observed all four primaries promoted by 468 ms, after reading the response. That is an upper bound on promotion time. Sorted fetch succeeded while degraded and after restart. The cluster returned to green.
* The [additional interruption trials](native-interrupt.json) and retry suite observed tagged parent and child tasks for six explicit cancellations and six client disconnects. Detection of cleanup took 52 to 99 ms including request and polling overhead. Across these trials 27 native scopes observed cancellation. A cancellation can also arrive before or after native work. Every measured cleanup returned open search contexts, request-breaker charges and active scopes to zero on each live node. A follow-up exact count passed. These checks do not prove that every retained cache or transport buffer was released.
* The [partial-failure suite](distributed_search.py) returned 9,000 hits in order and the exact sum across eight shards. An incompatible ninth shard produced eight successes and one failure when allowed, and a search error in strict mode. A separate parent and child task cancellation was observed in 85.5 ms.
* A preliminary short task finished before the observer found its children. The final interrupt workload uses 32 terms aggregations and waits for a live scope. The retry request adds aggregation work to widen the observation window. The test fails if it misses the in-flight work.

## HTTP results

[Raw timings](pressure-bench.jsonl) and [allocation samples](pressure-alloc.jsonl) use a single OpenSearch 3.9.0 cluster per phase in Linux sbx with JDK 25, one coordinating cluster manager and two data nodes. Each JVM had a fixed 768 MiB heap and two active processors. One replica per shard, four shards, 65,536 Java-indexed documents, stable routing preference, no request or query cache, no HTTP compression. The loopback test excluded Security and TLS to isolate transport and search work. [Security was tested separately](secure-count.md). Both engines ran with the plugin installed, toggling index.search.accelerated and index.fetch.accelerated together. The Java control uses OpenSearch query and fetch on the same index.

The count control intersects a term and a range with exact totals. Slow fetch requests 256 sorted hits of 1 KiB each, about 296 KB of JSON per response. The configured HTTP send buffer and client receive buffer are each 16 KiB. Slow clients read up to 16 KiB and pause 1 ms between reads. Latency includes waiting through the final response byte. JSON validation after receipt also affects closed-loop throughput. All measured responses were checked, including each returned payload. Native query counters advanced by four per accelerated request and zero for Java. Fetch counters advanced only for accelerated fetches.

Two rounds reversed engine order for each case and reversed the concurrency sweep. Each cell combines 512 timed operations on warmed persistent connections. Throughput divides completed requests by summed batch duration. Percentiles use nearest ranks of the pooled samples. RSS is the maximum sampled sum of resident pages across all three JVMs at roughly 20 ms intervals and batch boundaries, in MiB. It counts shared mappings per process and can miss shorter peaks. RSS includes memory retained from earlier cases on the same JVMs. Treat small differences as inconclusive.

Allocation measurements used a separate run of 128 requests per case and a separately instrumented native library. JVM bytes use the delta in ThreadMXBean total thread allocations. Native bytes count successful allocator requests, including the full new size of reallocations. Both are summed across the nodes and include background activity and stats reads. Neither includes allocations in the Python client. Values are KiB per completed request. Totals use unrounded measurements.

| Case | Clients | Engine | Req/s | p95 ms | p99 ms | Peak MiB | JVM KiB | Native KiB | Total KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| count | 1 | java | 182.4 | 11.83 | 15.56 | 3325 | 1593.5 | 0.0 | 1593.5 |
| count | 1 | native | 274.8 | 7.31 | 9.75 | 3307 | 836.4 | 401.4 | 1237.8 |
| count | 8 | java | 686.4 | 20.69 | 70.32 | 3307 | 1445.7 | 0.0 | 1445.7 |
| count | 8 | native | 816.6 | 18.82 | 27.14 | 3307 | 720.6 | 401.4 | 1122.0 |
| count | 32 | java | 971.4 | 58.49 | 66.41 | 3307 | 1305.3 | 0.0 | 1305.3 |
| count | 32 | native | 1191.0 | 39.52 | 46.78 | 3304 | 599.5 | 401.4 | 1000.9 |
| count | 64 | java | 1150.8 | 76.42 | 92.57 | 3303 | 1279.0 | 0.0 | 1279.0 |
| count | 64 | native | 1370.0 | 77.33 | 88.83 | 3304 | 538.9 | 401.4 | 940.3 |
| slow_fetch | 1 | java | 14.4 | 74.25 | 82.83 | 3311 | 4373.2 | 0.6 | 4373.7 |
| slow_fetch | 1 | native | 14.2 | 76.94 | 84.21 | 3311 | 3256.5 | 1354.0 | 4610.6 |
| slow_fetch | 8 | java | 104.0 | 84.72 | 108.41 | 3310 | 4198.7 | 0.6 | 4199.3 |
| slow_fetch | 8 | native | 104.6 | 82.78 | 104.97 | 3310 | 3156.4 | 1368.1 | 4524.5 |
| slow_fetch | 32 | java | 273.2 | 153.41 | 167.20 | 3309 | 3867.6 | 0.6 | 3868.1 |
| slow_fetch | 32 | native | 286.9 | 136.95 | 148.00 | 3309 | 2786.1 | 1361.7 | 4147.8 |
| slow_fetch | 64 | java | 304.2 | 268.28 | 317.75 | 3308 | 3521.2 | 0.6 | 3521.7 |
| slow_fetch | 64 | native | 293.5 | 286.16 | 320.66 | 3308 | 2637.2 | 1350.9 | 3988.1 |

The two timing rounds varied materially, especially for counts. For example Java single-client throughput increased from 119 to 387 requests/s between rounds. These are exploratory measurements with roughly six samples in the upper 1% per cell. They do not prove repeatable performance or establish a production SLO. The experiment covers data-node loss during query execution. It does not cover coordinator loss, a network partition, a fetch-stage retry or cancellation while the last HTTP bytes drain.

## Reproduction

Use a disposable Linux sbx copy and a fresh, loopback-only OpenSearch 3.9.0 distribution with the matching accelerated plugin, custom codecs, and a test store key. The runtime directory must not contain the Security plugin for this isolated test. The launcher uses HTTP ports 19720 through 19722 and transport ports 19820 through 19822. It kills only a child JVM it started. Use a dedicated work directory with no other nodes. Keep it between phases to preserve the index. The allocation builder temporarily edits and restores the FFI source in a disposable checkout. Its target library remains instrumented until rebuilt. Install the production build in the timing distribution before building the probe.

```sh
D=benchmarks/native-node
for phase in setup interrupt proof bench partial; do
  python3 "$D/cluster_pressure.py" dist replica-test "$phase" || exit 1
done
python3 "$D/distributed_probe.py" traffic.so
python3 "$D/prepare_pressure_probe.py" dist alloc-dist \
  opensearch-plugin/src/main/java/org/lucenerust/opensearch/RestStatsAction.java traffic.so
python3 "$D/cluster_pressure.py" alloc-dist replica-test alloc
```

The release build used crypto and mimalloc without default features. SHA-256 for the timed library was `30e37952ba8038d065c31d1d17c662f2ad589cc7da536c6add61903e4e5aa205`. The allocation library was `7a3b8abc10eb32f88e1161ec989b08719defe273001cd138838d198cae7262e6`.
