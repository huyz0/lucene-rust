# Direct writer under concurrent load

Rust served more requests per second in every paired cell of the final matrix. At 32 clients with paused readers, Rust delivered 485 requests/s at 91 ms p99 versus Java's 350 at 130 ms. At 64 clients Rust delivered 616 versus 405 requests/s, but p99 reached 415 ms versus Java's 354 ms. At 64 clients the two Rust rounds measured 541 and 691 requests/s, so the pooled figure hides substantial variation.

## Immediate readers

Times are milliseconds and memory is MiB. Write p99 covers the summed duration of socket writes for a request.

| Engine | Clients | Requests | Req/s | p50 | p95 | p99 | Write p50 | Write p99 | RSS | Peak |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Java | 1 | 575 | 35.9 | 22.36 | 40.57 | 42.08 | 7.94 | 21.42 | 230.05 | 268.65 |
| Rust | 1 | 1615 | 100.85 | 8.11 | 17.06 | 27.11 | 6.28 | 24.62 | 9.84 | 9.89 |
| Java | 8 | 4193 | 261.17 | 29.05 | 36.62 | 59.33 | 12.02 | 33.48 | 257.83 | 297.57 |
| Rust | 8 | 8961 | 559.37 | 13.3 | 19.33 | 30.54 | 10.73 | 26.9 | 16.33 | 17.57 |
| Java | 32 | 6962 | 433.19 | 65.93 | 127.82 | 164.79 | 25.39 | 85.06 | 364.56 | 414.68 |
| Rust | 32 | 12066 | 751.15 | 22.52 | 150.0 | 267.81 | 17.64 | 203.95 | 33.85 | 36.91 |
| Java | 64 | 6906 | 427.3 | 123.13 | 331.77 | 456.26 | 37.58 | 127.23 | 496.61 | 544.29 |
| Rust | 64 | 9855 | 609.33 | 49.19 | 372.05 | 650.74 | 39.77 | 586.12 | 51.76 | 55.89 |

## Readers paused for 50 ms

Times are milliseconds and memory is MiB. Write p99 covers the summed duration of socket writes for a request.

| Engine | Clients | Requests | Req/s | p50 | p95 | p99 | Write p50 | Write p99 | RSS | Peak |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Java | 1 | 400 | 13.65 | 71.88 | 78.38 | 84.47 | 57.26 | 64.53 | 229.9 | 268.55 |
| Rust | 1 | 400 | 16.16 | 59.73 | 69.37 | 78.81 | 57.69 | 76.35 | 9.57 | 9.69 |
| Java | 8 | 1656 | 102.78 | 76.62 | 82.52 | 89.3 | 59.72 | 65.97 | 237.99 | 288.24 |
| Rust | 8 | 2100 | 130.35 | 59.52 | 66.13 | 75.65 | 57.35 | 72.93 | 12.93 | 16.71 |
| Java | 32 | 5652 | 350.19 | 88.05 | 110.68 | 130.45 | 65.1 | 99.02 | 330.3 | 373.98 |
| Rust | 32 | 7826 | 484.86 | 63.12 | 77.94 | 90.78 | 60.42 | 87.07 | 25.52 | 31.02 |
| Java | 64 | 6586 | 404.58 | 139.05 | 266.95 | 354.13 | 89.75 | 226.26 | 497.53 | 556.71 |
| Rust | 64 | 9942 | 615.91 | 69.65 | 277.5 | 415.3 | 65.68 | 407.08 | 38.31 | 50.54 |

## Interpretation

For one client, the pause increased median write time from 6.28 to 57.69 ms in Rust and 7.94 to 57.26 ms in Java. This confirms the pause reached the sender. With immediate readers Rust throughput peaked at 32 clients. At 64, write p99 alone reached 586 ms. Completion counts ranged from 29 to 145 requests per Rust connection in one round and 27 to 139 in the other. Java ranged from 36 to 67 and 39 to 70. The long socket writes and uneven progress warrant a test with bounded active writers and a separate load host. These observations do not establish a cause.

A shorter pilot with less warmup also showed worse Rust p99 with immediate readers at 32 and 64 clients. The stalled 64-client p99 ranking flipped between the pilot and the final runs. Treat this comparison as sensitive to host load and warmup. The table excludes the pilot. All 85,695 measured responses in the final trials matched their references. The benchmark covers a repeated local query and excludes OpenSearch dispatch, security processing, TLS and remote shards.

## Reproduction

[concurrency.py](concurrency.py) builds one Java index and runs both engines on those files. Run from the spike worktree using the [wire benchmark prerequisites](wire.md) and a fresh output directory.

```sh
python opensearch-plugin/tools/coordinator/build.py ../opensearch-serverless
python -B opensearch-plugin/tools/coordinator/concurrency.py /path/to/lucene-core-10.5.1.jar /path/to/jackson-core-2.22.3.jar --out target/concurrency-test --seconds 8 --minimum 200
```

## Method

The test uses eight local shards, 32,768 indexed documents and a preloaded bucket term query returning 4,000 hits. Each response contains 4,475,841 JSON bytes and 4,477,158 bytes on the wire. [Rust](wire.rs) and [Java](ConcurrentWire.java) share read-only shard searchers across one blocking worker thread per connection. Both use the [direct 32 KiB writer](transport.md), TCP_NODELAY and HTTP/1.1 chunk framing. The JVM runs with a 256–512 MiB heap, batch compilation, a 0.25 compile threshold scaling factor and the incubator vector module. The Windows host reported 20 logical processors. Both server and client run on that host. Each server runs alone against the same [Rust client](load.rs) in a separate process.

Each client sends one trigger and waits for the full response before sending another. Each socket requests a 64 KiB receive buffer. Immediate readers drain continuously. Stalled readers pause for 50 ms after reading the first 32 KiB of every measured response. This models a temporary stall on every connection, without a sustained bandwidth cap. Timed writes measure wall time inside socket calls, including scheduling delays. They cannot isolate kernel blocking time.

Every trial uses a fresh server process and 320 warmup requests divided among the clients, plus one reference request. The first exploratory runs showed large Java latency spikes near 160 total requests, so the reported runs warm both engines past that point. After a common start barrier, every client runs for at least eight seconds and completes at least ceil(200 / clients) requests. There are two rounds with the order of engines, client counts and pause settings reversed. The driver compares every response to its worker process's reference bytes after stopping the latency timer. Reference JSON is checked across engines and trials for hit order, totals, source and float score bits.

Throughput divides total completions by the sum of both timed intervals including final outstanding requests and client validation. Percentiles use pooled nearest ranks from trigger to final byte, including any deliberate pause. This closed-loop load reduces the arrival rate when responses slow down. The results do not predict open-loop queueing latency. The loopback driver, operating system scheduling and memory bandwidth can all constrain throughput.

RSS is the median server working set sampled roughly every 100 ms during measurement. Peak is the higher of the two server lifetime high-water marks including startup and warmup. Both include runtime and mapped pages and exclude the load generator and kernel socket queues. These are whole-process measurements. They do not give per-request allocations. Each trial JSON records nanoseconds by connection, the measured socket buffer size and working-set samples. Server write series and client time series are in independent connection orders.
