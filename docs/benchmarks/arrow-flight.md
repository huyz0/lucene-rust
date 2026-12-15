# Flight SQL on a secured node

This benchmark measures an ADBC client reading through a Java Flight gateway
and an OpenSearch node on the same machine. The first hop uses mutual TLS and
the second uses HTTPS. Client credentials are checked by the Security plugin.
The server holds the authorized Java reader while the native SQL engine
produces Arrow IPC batches.

## Reviewed gateway on 15 December 2026

The gateway verifies the original credentials and fetches one fragment from
the authorized reader before sending the schema on DoGet. This run used the
packaged plugin and the repository benchmark script on the development build
based on `90c821e30`. It used the client versions and JVM limits described
below. The entire script, including the client, gateway and OpenSearch, shared
two logical CPUs on a busy WSL2 machine. The system reported 20 CPUs.
The measurements include other work on the machine and the effects of
scheduling at lower priority.

All 400 timed queries returned the expected ordered values and Arrow types.
For the encrypted accelerated projection of 5,000 visible rows, median
completion time grew from **28.16 ms** at one client to **80.20 ms** at four.
Aggregate throughput grew from 143,405 to 205,572 rows/s. With four clients
competing for two CPUs, more concurrency delivered modest throughput gains
and much higher latency. Different CPU affinity and host load prevent
attributing the change from the previous run to the extra policy check.

| Index | Query | Clients | First batch (ms) | End (ms) | Rows/s |
|---|---|---:|---:|---:|---:|
| flight_plain | projection | 1 | 62.48 | 68.79 | 56963 |
| flight_plain | projection | 4 | 142.67 | 163.92 | 109102 |
| flight_plain | selective | 1 | 44.39 | 49.35 | 870 |
| flight_plain | selective | 4 | 90.69 | 104.95 | 1611 |
| flight_plain | limit | 1 | 34.33 | 37.13 | 2140 |
| flight_plain | limit | 4 | 67.28 | 77.01 | 4466 |
| flight_plain | count | 1 | 26.26 | 32.42 | 27 |
| flight_plain | count | 4 | 60.31 | 69.99 | 47 |
| flight_java | projection | 1 | 41.91 | 45.74 | 102680 |
| flight_java | projection | 4 | 87.00 | 99.62 | 179646 |
| flight_java | selective | 1 | 44.93 | 46.36 | 927 |
| flight_java | selective | 4 | 63.74 | 75.09 | 2156 |
| flight_java | limit | 1 | 26.17 | 28.60 | 2831 |
| flight_java | limit | 4 | 60.49 | 71.06 | 4661 |
| flight_java | count | 1 | 19.83 | 22.62 | 38 |
| flight_java | count | 4 | 52.01 | 61.73 | 54 |
| flight_native | projection | 1 | 26.81 | 28.16 | 143404 |
| flight_native | projection | 4 | 69.12 | 80.20 | 205572 |
| flight_native | selective | 1 | 19.87 | 23.47 | 1653 |
| flight_native | selective | 4 | 50.09 | 56.14 | 2911 |
| flight_native | limit | 1 | 21.34 | 29.71 | 3241 |
| flight_native | limit | 4 | 52.19 | 58.39 | 5643 |
| flight_native | count | 1 | 21.18 | 25.00 | 33 |
| flight_native | count | 4 | 48.60 | 59.58 | 58 |
| rotation_first | projection | 1 | 21.77 | 24.12 | 168600 |
| rotation_first | projection | 4 | 47.36 | 59.75 | 294355 |
| rotation_first | selective | 1 | 16.53 | 21.28 | 1959 |
| rotation_first | selective | 4 | 42.70 | 50.83 | 3090 |
| rotation_first | limit | 1 | 14.36 | 16.54 | 5089 |
| rotation_first | limit | 4 | 44.96 | 52.74 | 6362 |
| rotation_first | count | 1 | 16.08 | 19.24 | 48 |
| rotation_first | count | 4 | 48.20 | 56.00 | 57 |

### Indexing impact with two CPUs

| Index | Idle median (ms) | Paired median (ms) | Paired / idle |
|---|---:|---:|---:|
| flight_plain | 40.33 | 66.04 | 1.64× |
| flight_java | 53.65 | 93.46 | 1.74× |
| flight_native | 56.01 | 106.53 | 1.90× |
| rotation_first | 63.80 | 101.73 | 1.59× |

Median bulk-and-refresh latency rose by **90%** on the accelerated encrypted
index when one projection ran concurrently. All four cases show contention.
Use an isolated read replica or lower query concurrency when indexing
latency matters. Validate the tradeoff with your own load before setting
capacity. Each comparison uses only five pairs.

The [reviewed run samples](../../benchmarks/arrow-flight/results/2026-12-15.json)
include per-query timings and the indexing trials. To repeat this CPU allocation
on a Linux machine where CPUs 18 and 19 are available, use the following
command after the correctness check in the reproduction section.

```sh
nice -n 10 taskset -c 18,19 bash scripts/bench-arrow-flight.sh --rows 10000 --clients 1 4 --reps 5 --warmups 2
```

## Earlier development build on 14 December 2026

This build checked the pinned view on batch pulls. It predates the additional
check before DoGet schema delivery. Use the reviewed run above when evaluating
the current gateway.


This run used an uncommitted development build based on `90c821e30` on WSL2
Linux x86-64, with 20 logical CPUs visible. OpenSearch 3.9.0 and the gateway
each used JDK 25 with two active processors, with 1 GiB and 512 MiB of heap
respectively. The client used Python 3.14.4, PyArrow 26.0.1 and ADBC Flight SQL
1.13.0. The release library used mimalloc. The plugin was packaged by Gradle. The run used
staged dependencies and a shared development machine. The reproduction
commands below use the repository scripts.

With 10,000 indexed documents and 5,000 visible rows, the encrypted accelerated
projection took **48.06 ms** at one client and **45.22 ms** at four. Four
clients together received about **386,500 rows/s**. The equivalent run with
a disposable wrapping-key provider and zero key cache TTLs took 40.66 ms at
one client. That case ran last, after substantial JVM warmup.

The one-row count on the accelerated local-keystore index took 39.36 ms
at one client. Preparing and executing a query involves several authenticated
HTTPS exchanges. Each pull reapplies security to the pinned snapshot and
compares the visible documents, fields and masks. A preliminary build without
that policy check measured 23.18 ms on the single-client projection but
failed to detect a role update. Its results are unsuitable for deployment.
The measurements were taken under different machine loads, so the difference
cannot be attributed solely to policy enforcement.

The table reports medians in milliseconds. Throughput counts output rows, so
a count query contributes only one row per completed statement.

| Index | Query | Clients | First batch (ms) | End (ms) | Rows/s |
|---|---|---:|---:|---:|---:|
| `flight_plain` | projection | 1 | 82.78 | 89.66 | 47547 |
| `flight_plain` | projection | 4 | 110.64 | 150.80 | 126432 |
| `flight_plain` | selective | 1 | 58.77 | 64.28 | 731 |
| `flight_plain` | selective | 4 | 48.73 | 54.69 | 3057 |
| `flight_plain` | limit | 1 | 46.04 | 51.12 | 1742 |
| `flight_plain` | limit | 4 | 46.56 | 52.67 | 5656 |
| `flight_plain` | count | 1 | 42.59 | 47.44 | 19 |
| `flight_plain` | count | 4 | 44.87 | 52.51 | 36 |
| `flight_java` | projection | 1 | 49.17 | 54.36 | 82748 |
| `flight_java` | projection | 4 | 47.19 | 51.72 | 325336 |
| `flight_java` | selective | 1 | 44.49 | 49.56 | 911 |
| `flight_java` | selective | 4 | 42.31 | 47.93 | 3284 |
| `flight_java` | limit | 1 | 37.98 | 43.02 | 2030 |
| `flight_java` | limit | 4 | 41.84 | 47.44 | 7559 |
| `flight_java` | count | 1 | 41.63 | 46.58 | 19 |
| `flight_java` | count | 4 | 40.30 | 44.54 | 77 |
| `flight_native` | projection | 1 | 43.34 | 48.06 | 94970 |
| `flight_native` | projection | 4 | 40.14 | 45.22 | 386507 |
| `flight_native` | selective | 1 | 39.45 | 43.35 | 998 |
| `flight_native` | selective | 4 | 36.32 | 40.66 | 4135 |
| `flight_native` | limit | 1 | 36.69 | 40.95 | 2185 |
| `flight_native` | limit | 4 | 36.44 | 42.17 | 8090 |
| `flight_native` | count | 1 | 34.37 | 39.36 | 22 |
| `flight_native` | count | 4 | 31.62 | 36.11 | 94 |
| `rotation_first` | projection | 1 | 36.38 | 40.66 | 119002 |
| `rotation_first` | projection | 4 | 33.24 | 36.70 | 477780 |
| `rotation_first` | selective | 1 | 37.93 | 42.38 | 1054 |
| `rotation_first` | selective | 4 | 34.82 | 40.20 | 4342 |
| `rotation_first` | limit | 1 | 35.94 | 40.57 | 2273 |
| `rotation_first` | limit | 4 | 29.76 | 33.99 | 10447 |
| `rotation_first` | count | 1 | 20.36 | 23.25 | 39 |
| `rotation_first` | count | 4 | 22.56 | 26.19 | 130 |

### Indexing impact

| Index | Idle median (ms) | Paired median (ms) | Paired / idle |
|---|---:|---:|---:|
| `flight_plain` | 56.13 | 59.49 | 1.06× |
| `flight_java` | 78.19 | 75.59 | 0.97× |
| `flight_native` | 75.74 | 98.14 | 1.30× |
| `rotation_first` | 73.96 | 78.08 | 1.06× |

The largest increase was 30% on the accelerated local-keystore index.
Five pairs per index give only a preliminary indication of contention.
The standard encrypted case was 3% faster while paired. Neither that small
difference nor the slow first plaintext trial establishes a benefit from
concurrency or encryption. Repeat in randomized order on dedicated machines
with production-sized data and your key provider before making a capacity decision.

Download the [raw samples](../../benchmarks/arrow-flight/results/2026-12-14.json).
The packaged run covers 400 timed queries plus warmups and indexing trials.
It completed with no gateway exceptions or failed result checks.

## Reproduce the run

Build the plugin zip for OpenSearch 3.9.0. Use a Linux host with JDK 25,
OpenSSL and the Python packages in the [Flight SQL guide](../../site/src/guides/flight.md). Run from the repository
root with enough space for a disposable node. Run the correctness check first.

```sh
bash scripts/verify-arrow-flight.sh
bash scripts/bench-arrow-flight.sh --rows 10000 --clients 1 4 --reps 5 --warmups 2
```

The benchmark writes `target/flight-results.json` with individual timings,
environment details, client versions and validation counts. A failed query,
unexpected data type or incorrect value stops the run. Each worker reuses
one connection and performs its own warmups before waiting for its peers.

| Index | Engine | Store |
|---|---|---|
| `flight_plain` | Standard | Plaintext |
| `flight_java` | Standard | Encrypted with the local keystore |
| `flight_native` | Accelerated | Encrypted with the local keystore |
| `rotation_first` | Accelerated | Disposable OpenSearch key provider, both key cache TTLs zero |

The fixture wraps data keys within the JVM. Already-open readers may hold
decrypted buffers. A zero key cache TTL does not imply one provider request
per query. Cloud KMS latency and network failures remain unmeasured.

Half the rows belong to the permitted team. The role also hides one field
and masks a keyword. Timed queries read a numeric column or count visible
documents. Mask correctness is checked separately. The projection and
selective range are ordered by price. The limit returns the first 100 visible
prices. Every result is compared to an independently generated Int64 array.

## Interpret the timings

The client clock starts before execution, including statement preparation,
and stops after consuming the final batch. First-batch latency stops at the
first batch delivered to Python. Throughput uses the entire timed interval
across workers, including validation, and logical Arrow bytes before transport
overhead. The report includes observed p95 and p99. With five samples per
client these tail estimates are too noisy for service objectives.

For the indexing comparison, the writer upserts 500 restricted documents
with immediate refresh. Trials alternate the order of a write alone and a
write released from a barrier alongside one ordered scan. The scan has to
return the same permitted rows throughout. The ratio divides paired median
write latency by idle median write latency. Scheduling can limit actual overlap.

All cases include authentication, authorization and transport security.
These comparisons do not isolate TLS cost or KMS latency. File layout,
page cache, JVM warmup and run order also affect comparisons between stores.
