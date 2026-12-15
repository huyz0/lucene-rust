# Flight SQL on a secured node

An ADBC client read 5,000 visible prices from an encrypted accelerated shard
in **12.47 ms** median with one client. Four clients reached **446,020 rows/s**
together at 38.15 ms median latency. In the same run, a concurrent scan raised
median bulk and refresh latency on this shard by 71%. Measure write latency
under your own load before increasing read concurrency.

## OpenSearch secure gRPC listener

Measured on 15 December 2026 from the working tree based on `483748dda`.
The client connects directly to OpenSearch 3.9.0 with mutual TLS. The Security
plugin authenticates calls and checks the local Arrow action. One JVM holds
the searcher, native engine and Flight service. The run used a Linux x86-64
WSL2 host, two logical CPUs shared by node and client, a 1 GiB node heap,
Python 3.14.4, PyArrow 26.0.1 and ADBC Flight SQL 1.13.0. All 400 timed reads
passed value and type checks. Each index held 10,000 rows. Each client ran
two warmups and five measured repetitions per case.

The first four-client run exposed a race between completion and slot release.
The service now closes the reader before acknowledging completion. With that
fix and a fixed 100 ms readiness poll, the accelerated encrypted projection
took 114.04 ms with one client and 135.03 ms with four. The run below checks
readiness after 1 ms, doubling to a maximum of 100 ms when the consumer stays
blocked. Timing varies with host load. OpenSearch uses shaded gRPC Netty, so
Arrow can fall back to copying buffers on output. These figures include that
cost and do not establish zero-copy transport.

| Index | Query | Clients | First batch (ms) | End (ms) | Rows/s |
|---|---|---:|---:|---:|---:|
| flight_plain | projection | 1 | 24.10 | 27.89 | 170805 |
| flight_plain | projection | 4 | 39.38 | 50.70 | 332342 |
| flight_plain | selective | 1 | 17.22 | 19.37 | 2127 |
| flight_plain | selective | 4 | 27.79 | 33.97 | 4610 |
| flight_plain | limit | 1 | 11.51 | 13.00 | 6544 |
| flight_plain | limit | 4 | 19.94 | 23.99 | 12181 |
| flight_plain | count | 1 | 8.78 | 11.64 | 72 |
| flight_plain | count | 4 | 19.33 | 24.86 | 119 |
| flight_java | projection | 1 | 13.93 | 17.62 | 257431 |
| flight_java | projection | 4 | 38.13 | 50.50 | 315227 |
| flight_java | selective | 1 | 11.50 | 12.22 | 2739 |
| flight_java | selective | 4 | 30.15 | 35.68 | 4692 |
| flight_java | limit | 1 | 9.97 | 12.32 | 5307 |
| flight_java | limit | 4 | 19.70 | 27.40 | 11199 |
| flight_java | count | 1 | 9.42 | 11.34 | 61 |
| flight_java | count | 4 | 19.18 | 24.83 | 120 |
| flight_native | projection | 1 | 9.47 | 12.47 | 342546 |
| flight_native | projection | 4 | 27.56 | 38.15 | 446020 |
| flight_native | selective | 1 | 11.98 | 13.72 | 2969 |
| flight_native | selective | 4 | 28.30 | 35.64 | 4345 |
| flight_native | limit | 1 | 8.11 | 9.66 | 8016 |
| flight_native | limit | 4 | 23.04 | 29.10 | 10706 |
| flight_native | count | 1 | 7.95 | 10.03 | 79 |
| flight_native | count | 4 | 19.75 | 25.28 | 118 |
| rotation_first | projection | 1 | 14.74 | 17.65 | 253109 |
| rotation_first | projection | 4 | 23.54 | 27.48 | 562004 |
| rotation_first | selective | 1 | 10.39 | 11.72 | 2260 |
| rotation_first | selective | 4 | 23.24 | 29.83 | 4956 |
| rotation_first | limit | 1 | 7.49 | 9.36 | 8771 |
| rotation_first | limit | 4 | 26.74 | 33.52 | 9575 |
| rotation_first | count | 1 | 7.78 | 11.36 | 72 |
| rotation_first | count | 4 | 22.07 | 26.17 | 126 |

### Indexing impact

| Index | Idle median (ms) | Paired median (ms) | Paired / idle |
|---|---:|---:|---:|
| flight_plain | 39.66 | 56.72 | 1.43x |
| flight_java | 73.61 | 65.30 | 0.89x |
| flight_native | 51.56 | 88.21 | 1.71x |
| rotation_first | 73.99 | 74.06 | 1.00x |

These five pairs per table are sensitive to scheduling and refresh timing.
A ratio below one does not demonstrate that scans improve indexing. The
previous two-process design measured 28.16 ms and 80.20 ms for the same
encrypted projection at one and four clients. The runs were on a shared
machine at different times, so the difference cannot be attributed solely
to removing the HTTP hop.

## Reproduce the run

Build the OpenSearch 3.9.0 plugin with `-Pflight`. Use a Linux host with JDK 25,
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
