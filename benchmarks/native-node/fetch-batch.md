# Bounded stored-field fetch under backpressure

[Follow-up profiling, allocator comparisons and experimental results](experiments/README.md)

The release criterion is **not met**. The allocation probe shows substantially less copying inside the native reader. Security, JSON serialization and transport still contribute to end-to-end cost. With accelerated indexing and Security, slow fetch was slower than Java at all four client counts. At 64 clients it reached 223.7 versus 235.8 requests/s. JVM allocation fell by 306 KiB/request but the extra native allocation more than offset it.

## What changed

The reader recycles chunk storage across nearby reads within a segment. A leaf may use the IDs supplied by OpenSearch to return up to 32 already-selected documents, framed in at most 64 KiB. Rust reuses a single encoding vector within that call. Java copies the completed frames into one reusable heap buffer and replays them through the existing visitor. It retains no native pointers. The request breaker covers the heap buffer and ID payload when first used, in addition to the existing per-hit estimates. The thread can retain 64 KiB of heap scratch plus the existing bounded native call scratch after fetch. Plans are discarded at phase exit. Reading ahead may decode a hit that the visitor never needs.

Only the internal document transfer changed. OpenSearch still owns HTTP, response JSON, field filtering, masking and task handling. No new REST endpoint or network plugin is installed.

## Allocation isolation

[FetchAllocationBench.java](FetchAllocationBench.java) reads 256 stored 1 KiB values from the same single-segment Java-written SearchHotBench index. Run it in separate JVMs with the prior and current allocation libraries, passing the index path and setting the accelerated.library.path system property. The old library lacks the optional symbol, so the batch plan safely declines. Each row averages 100 warmed pages. All four cases in each library returned the same total encoded length. Independent byte-level tests compare individual hits with the scalar reader. The probe counts allocation and reallocation traffic, not retained bytes.

| Doc ID stride | Prior bytes/page | Reuse only | Reuse and batch | Reduction |
|---:|---:|---:|---:|---:|
| 1 | 863,171 | 617,715 | 91,595 | 89.4% |
| 7 | 2,424,211 | 617,715 | 91,595 | 96.2% |

[Before](fetch-batch/traffic23.fetch) and [after](fetch-batch/traffic24.fetch). Each new batch case served 25,600 measured hits through the batch path.

## What the comparisons measure

Same [cluster pressure protocol](cluster-pressure.md) in sbx with one coordinator, two data nodes, four primary shards, one replica and 65,536 documents. Each engine pair shares the index. Java disables both accelerated search and fetch. The accelerated setting enables both. On a standard-engine index with Security installed, only the queries accelerated. The accelerated indexing engine additionally allowed native fetch under the security wrapper. Compare read modes within a table. Index layouts, TLS and source contents differ across tables.

The restricted reader sees only n < 32,768. Requests verify exact counts, shard success and all 256 sorted hits with their 1 KiB payloads. Each secured hit must omit secret and include a masked private_id. TLS uses local demo certificates. The original high-cardinality aggregation is checked before timing. No measured shard query reverted to Java in accelerated mode. The secured logs recorded a sum of total and sequential fetch counts, so those counters show path presence only. The harness now records the subset separately.

Each cell combines two reversed-order rounds of 256 calls, with warmed persistent connections. Slow clients read 16 KiB at a time and pause 1 ms between reads. The HTTP send and client receive buffers request 16 KiB. The timer ends at the last byte. Validation runs between calls and therefore affects throughput. p95 and p99 are nearest ranks over the 512 pooled durations. Peak is the maximum sum of three process RSS readings sampled every 20 ms, including already resident memory. The same JVMs run multiple cases. Small RSS differences do not establish lower peak memory. Allocation measurements use a separate instrumented distribution, 128 calls per cell, and include all node activity. They exclude client-side memory. These short closed-loop trials cannot rule out long-run retention or very rare tail events.

## Same-index checks

In the unsecured [pre-change allocation run](fetch-batch/baseline24.jsonl) the 64-client slow fetch allocated 1,180.7 KiB of native traffic per request. With the new reader it allocated 648.9 KiB, a 45% reduction. Combined allocation was below Java at each tested client count. At 64 clients, throughput and both latency percentiles also improved over Java. The 1- and 32-client cases still missed latency targets. Count-only native allocation traffic was unchanged in this comparison.

The unsecured [replica trial](fetch-batch/replica-proof.json) lost a data process while four shard tasks were active. The surviving node executed all four shards and the request returned the expected 30,000 buckets in 408 ms. Promotion was observed at 426 ms. Twelve cancellation and disconnect probes, including [forced in-flight cases](fetch-batch/native-interrupt.json), drained within 50–117 ms. Sampled search contexts, request breaker bytes and active native scopes all returned to zero. Ordered hits, strict and partial failures, and parent and child cancellation also passed. These checks do not cover a coordinator failure, a partition, retry during fetch, or cancellation during the final HTTP write.

## Security with accelerated indexing

[Timings](fetch-batch/engine-secure-pressure-bench.jsonl) and [allocations](fetch-batch/engine-secure-pressure-alloc.jsonl).

| Request | Clients | Read mode | req/s | p95 ms | p99 ms | Peak MiB | JVM KiB/req | Native KiB/req | Combined KiB/req |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| count | 1 | Java | 110.1 | 19.47 | 21.93 | 3497 | 2180.1 | 0.0 | 2180.1 |
| count | 1 | accelerated | 133.0 | 14.27 | 16.98 | 3496 | 1866.3 | 316.9 | 2183.2 |
| count | 8 | Java | 417.0 | 36.26 | 61.34 | 3496 | 2040.4 | 0.0 | 2040.4 |
| count | 8 | accelerated | 373.5 | 37.75 | 80.93 | 3496 | 1739.7 | 316.9 | 2056.6 |
| count | 32 | Java | 534.9 | 110.50 | 133.76 | 3495 | 1909.2 | 0.0 | 1909.2 |
| count | 32 | accelerated | 614.2 | 83.65 | 92.70 | 3490 | 1622.0 | 316.9 | 1938.9 |
| count | 64 | Java | 531.3 | 193.76 | 220.27 | 3485 | 1864.1 | 0.0 | 1864.1 |
| count | 64 | accelerated | 556.0 | 210.18 | 269.12 | 3486 | 1594.4 | 316.9 | 1911.3 |
| slow_fetch | 1 | Java | 13.4 | 79.16 | 86.72 | 3503 | 8734.1 | 0.6 | 8734.6 |
| slow_fetch | 1 | accelerated | 12.7 | 87.68 | 95.96 | 3508 | 8612.4 | 649.5 | 9261.9 |
| slow_fetch | 8 | Java | 94.7 | 95.14 | 115.83 | 3500 | 8571.3 | 0.6 | 8571.9 |
| slow_fetch | 8 | accelerated | 92.3 | 102.43 | 116.47 | 3500 | 8382.5 | 668.0 | 9050.5 |
| slow_fetch | 32 | Java | 225.6 | 182.49 | 207.92 | 3499 | 7966.9 | 0.6 | 7967.4 |
| slow_fetch | 32 | accelerated | 210.2 | 204.45 | 229.33 | 3500 | 7765.7 | 658.4 | 8424.2 |
| slow_fetch | 64 | Java | 235.8 | 353.13 | 397.07 | 3499 | 7800.9 | 0.6 | 7801.5 |
| slow_fetch | 64 | accelerated | 223.7 | 377.54 | 415.89 | 3498 | 7495.1 | 646.9 | 8142.1 |

## Security with standard indexing

[Timings](fetch-batch/secure-pressure-bench.jsonl) and [allocations](fetch-batch/secure-pressure-alloc.jsonl).

| Request | Clients | Read mode | req/s | p95 ms | p99 ms | Peak MiB | JVM KiB/req | Native KiB/req | Combined KiB/req |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| count | 1 | Java | 116.4 | 16.56 | 18.65 | 3482 | 2155.9 | 0.0 | 2155.9 |
| count | 1 | accelerated | 154.8 | 11.36 | 13.74 | 3481 | 1838.5 | 316.9 | 2155.4 |
| count | 8 | Java | 468.5 | 28.80 | 44.04 | 3481 | 2018.2 | 0.0 | 2018.2 |
| count | 8 | accelerated | 406.5 | 37.41 | 56.96 | 3481 | 1712.8 | 316.9 | 2029.7 |
| count | 32 | Java | 525.5 | 110.37 | 125.70 | 3480 | 1868.6 | 0.0 | 1868.6 |
| count | 32 | accelerated | 609.3 | 77.91 | 89.28 | 3480 | 1568.1 | 316.9 | 1885.0 |
| count | 64 | Java | 557.7 | 192.44 | 245.79 | 3477 | 1806.4 | 0.0 | 1806.4 |
| count | 64 | accelerated | 543.6 | 215.26 | 264.47 | 3478 | 1525.8 | 316.9 | 1842.7 |
| slow_fetch | 1 | Java | 13.4 | 78.59 | 98.76 | 3486 | 8694.6 | 0.6 | 8695.2 |
| slow_fetch | 1 | accelerated | 12.9 | 87.15 | 104.87 | 3486 | 9015.1 | 345.8 | 9360.8 |
| slow_fetch | 8 | Java | 93.0 | 102.52 | 123.40 | 3485 | 8504.7 | 0.6 | 8505.2 |
| slow_fetch | 8 | accelerated | 91.7 | 98.93 | 125.74 | 3485 | 8769.9 | 345.8 | 9115.7 |
| slow_fetch | 32 | Java | 213.5 | 191.04 | 234.95 | 3484 | 7866.0 | 0.6 | 7866.6 |
| slow_fetch | 32 | accelerated | 201.1 | 219.47 | 241.65 | 3484 | 8238.3 | 345.8 | 8584.1 |
| slow_fetch | 64 | Java | 230.6 | 360.07 | 422.77 | 3484 | 7692.5 | 0.6 | 7693.1 |
| slow_fetch | 64 | accelerated | 215.6 | 414.20 | 484.38 | 3483 | 7986.3 | 345.8 | 8332.0 |

## Standard indexing without Security

[Timings](fetch-batch/pressure-bench.jsonl) and [allocations](fetch-batch/pressure-alloc.jsonl).

| Request | Clients | Read mode | req/s | p95 ms | p99 ms | Peak MiB | JVM KiB/req | Native KiB/req | Combined KiB/req |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| count | 1 | Java | 152.9 | 13.71 | 16.56 | 3319 | 2189.1 | 0.0 | 2189.1 |
| count | 1 | accelerated | 218.3 | 8.72 | 11.96 | 3318 | 882.5 | 713.8 | 1596.4 |
| count | 8 | Java | 585.6 | 29.61 | 39.47 | 3318 | 2044.5 | 0.0 | 2044.5 |
| count | 8 | accelerated | 774.9 | 18.03 | 22.75 | 3318 | 771.9 | 713.8 | 1485.8 |
| count | 32 | Java | 867.7 | 54.68 | 66.56 | 3318 | 1888.6 | 0.0 | 1888.6 |
| count | 32 | accelerated | 852.5 | 70.34 | 80.54 | 3318 | 639.1 | 713.8 | 1352.9 |
| count | 64 | Java | 856.8 | 100.46 | 112.95 | 3317 | 1897.8 | 0.0 | 1897.8 |
| count | 64 | accelerated | 1026.0 | 92.59 | 111.12 | 3318 | 624.7 | 713.8 | 1338.6 |
| slow_fetch | 1 | Java | 14.1 | 75.93 | 83.06 | 3322 | 4324.2 | 0.6 | 4324.8 |
| slow_fetch | 1 | accelerated | 13.5 | 97.53 | 105.84 | 3324 | 3331.1 | 648.9 | 3980.0 |
| slow_fetch | 8 | Java | 107.1 | 81.93 | 94.20 | 3321 | 4153.5 | 0.6 | 4154.1 |
| slow_fetch | 8 | accelerated | 106.5 | 80.55 | 89.33 | 3321 | 3191.1 | 638.8 | 3829.8 |
| slow_fetch | 32 | Java | 304.4 | 127.18 | 143.62 | 3320 | 3810.4 | 0.6 | 3810.9 |
| slow_fetch | 32 | accelerated | 292.0 | 142.74 | 155.47 | 3321 | 2805.2 | 655.3 | 3460.6 |
| slow_fetch | 64 | Java | 300.4 | 276.49 | 312.50 | 3320 | 3425.5 | 0.6 | 3426.1 |
| slow_fetch | 64 | accelerated | 302.5 | 266.32 | 299.16 | 3320 | 2716.0 | 648.9 | 3365.0 |

## Reproduce

Follow [the original setup](cluster-pressure.md#reproduction) in an isolated sbx. Use a fresh index directory per configuration and the same one for setup, timing and allocation. The secured distributions additionally need the Security plugin, its demo installer and the e2e Python helpers. Use two different strong disposable passwords in PRESSURE_ADMIN_PASSWORD and PRESSURE_READER_PASSWORD. The setup phase configures the demo certificates on a fresh distribution. Run on loopback only.

```sh
D=benchmarks/native-node
export PYTHONPATH="$PWD/opensearch-plugin/e2e"
python3 "$D/cluster_pressure.py" secure-dist secured-data setup --security
python3 "$D/prepare_pressure_probe.py" secure-dist secure-alloc \
  opensearch-plugin/src/main/java/org/lucenerust/opensearch/RestStatsAction.java traffic.so
for option in standard engine; do
  if [ "$option" = engine ]; then
    set -- --security --engine
    data=secured-engine-data
    python3 "$D/cluster_pressure.py" secure-dist "$data" setup "$@"
  else
    set -- --security
    data=secured-data
  fi
  python3 "$D/cluster_pressure.py" secure-alloc "$data" alloc "$@"
  python3 "$D/cluster_pressure.py" secure-dist "$data" bench "$@"
done
```

Timed library SHA-256 `543ac8d83f60ec75c28f19b6846ba493714521e158a1abad905e43326bd47a08`. Allocation probe SHA-256 `40da4b362521bffb4855c92fb2707e35d8af4f9cf6a841b9e1c3e7eb796b4f3b`. The final Rust source names the numeric limits for the wire checker. Both builds used the same values.
