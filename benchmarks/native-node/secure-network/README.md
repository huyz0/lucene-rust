# Secure network experiment

Keep OpenSearch's Java HTTP, gRPC and node transports. This sbx experiment found no consistent benefit from routing TLS records through an extra native hop. It leaves the shipping plugin and OpenSearch core unchanged.

## Scope

The Java [benchmark plugin](RelayPlugin.java) registers a secure auxiliary transport on the coordinator only. A [Rust library](../../../crates/lucene-ffi/tools/secure_relay.rs) loaded via FFM forwards opaque TCP traffic from 127.0.0.1 ports 19640 and 19641 to the original HTTPS and secure gRPC listeners on 19840 and 19741. Coordinator CPU includes its Rust threads. Only OpenSearch terminates TLS, parses HTTP or protobuf, authorizes requests, dispatches search and delivers results. Node transport stays on OpenSearch Security TLS throughout. Stock means stock search with Security and the dormant harness plugin installed. Standard is the original accelerated plugin with its direct shortcut disabled. Enhanced is the current worktree. Both accelerated variants use the same current native library.

This measures the incremental cost of a relay. It cannot estimate the savings from replacing Netty, TLS or the HTTP and protobuf codecs. Never deploy the relay. The upstream sees a loopback peer, which changes address-based policies and audit records. It uses two blocking threads per connection, a 96-connection cap, 90-second socket timeouts and a single-use JVM lifecycle. Stop joins listeners. Active connections can live until close, timeout or process exit. There is no production breaker integration, certificate reload test, external client certificate test, IP-policy parity test, or cancellation/failover proof for the relay.

## Protocol checks

OpenSearch 3.9.0, three processes on one host, one coordinator and two data nodes. The fixture has 65,536 documents, four shards and one replica. Clients trust the disposable demo CA with hostname verification enabled. A restricted reader sees exactly 32,768 documents, no secret field and a masked private identifier. HTTP/1.1 and negotiated HTTP/2 over TLS 1.3 both returned 401 without credentials and 403 for a roleless user. Unary gRPC over TLS returned UNAUTHENTICATED and PERMISSION_DENIED respectively. Both routes checked reader totals and fields. The main HTTP workload additionally checked every sorted ID and payload. Checks use synthetic data and Basic auth. They do not establish parity for other identity providers.

The bundled gRPC client has a ServerStreamSearch stub. The server returned UNIMPLEMENTED on both routes. No gRPC streaming result is counted. Paced HTTP is a client reading 16 KiB chunks with 1 ms sleeps, not evidence of incremental server-side search result production.

## Network results

Two enhanced JVM launches. Each HTTP shape alternates Java, relay, relay, Java. Four measured batches per route and client count, each 128 requests with 96 warmups. Rates combine equal-sized batches by elapsed time. Latencies are averages of batch statistics, including the tail percentiles. CPU is the sum of process tick deltas on all three nodes per timed request. Each row below is Java / relay.

| Clients | Query | Requests/s | Mean ms | p95 ms | p99 ms | CPU ms |
|---:|---|---:|---:|---:|---:|---:|
| 1 | Count | 121 / 129 | 8.21 / 7.74 | 12.28 / 11.13 | 15.68 / 14.15 | 26.68 / 22.07 |
| 1 | Page | 64 / 69 | 14.23 / 13.19 | 20.14 / 17.98 | 29.63 / 32.85 | 47.09 / 39.67 |
| 1 | Paced page | 30 / 29 | 31.90 / 33.27 | 38.32 / 41.04 | 41.74 / 66.09 | 21.78 / 23.55 |
| 8 | Count | 697 / 681 | 10.84 / 11.19 | 15.75 / 31.39 | 17.74 / 33.54 | 6.50 / 6.09 |
| 8 | Page | 221 / 213 | 33.48 / 34.27 | 62.07 / 58.66 | 72.89 / 67.57 | 18.59 / 20.21 |
| 8 | Paced page | 158 / 152 | 47.84 / 48.67 | 58.54 / 60.82 | 66.31 / 72.08 | 18.52 / 18.32 |

Unary gRPC used one client, 10 hits, 64 warmups and 256 calls per route. Java first measured 18.91 ms, followed by 13.80 via the relay. Relay first measured 19.72 ms, followed by 13.60 via Java. Both second runs won. JVM warmup is a larger effect than the route here. HTTP's first client and short tail samples also show considerable noise.

## Fetch, field security and serialization

Separate runs used the Java endpoints only, with one 128-request batch per cell, 96 warmups per cell and one JVM launch per variant. Compare these to each other. The alternating network test runs many more requests before reaching eight clients. It cannot serve as the control here. The first two variants also have separate fixture indexes generated from the same documents. All enhanced variants reuse the same persisted index. Query and fetch counters were checked. These single-host, short runs include compilation and background activity and do not qualify any change for release.

| Eight clients, 256 hits | Requests/s | Mean ms | p95 ms | p99 ms | CPU ms | Node TX kB |
|---|---:|---:|---:|---:|---:|---:|
| Stock | 192 | 38.14 | 52.42 | 57.79 | 24.53 | 362 |
| Standard accelerated | 136 | 55.72 | 75.31 | 80.60 | 33.75 | 362 |
| Enhanced baseline | 169 | 43.24 | 88.11 | 96.09 | 26.09 | 362 |
| Direct FFM buffer | 130 | 57.09 | 109.20 | 115.82 | 29.84 | 362 |
| Node compression | 157 | 47.05 | 95.07 | 104.93 | 29.69 | 65 |
| Default visitor specialization | 183 | 40.80 | 85.58 | 91.47 | 24.69 | 362 |
| Direct buffer plus specialization | 167 | 44.26 | 89.41 | 97.86 | 27.11 | 362 |

The visitor variant is the only fetch candidate worth repeating. Its observed throughput rose 8.4% against the enhanced baseline, but it still trailed stock and its p99 was 91.47 ms versus stock's 57.79 ms. The count-only control ranged from 383 to 565 requests/s across fetch variants even though no hits were fetched. That variability makes the observed fetch gain inconclusive. Repeat warmed, randomized forks before promotion.

Transport TX is summed across three nodes from the transport statistics counter. It includes warmup, diagnostic requests and unrelated cluster traffic divided by the number of searches including warmup. It is distinct from HTTP body size, TLS bytes and memory copies. Compressing this highly repetitive payload saved 82% of inter-node bytes but used 14% more process CPU. Recheck on a bandwidth-limited link with representative source entropy before considering compression.

The baseline request returned 314.4 kB over HTTP. Suppressing source reduced the body to 17.4 kB, node TX to 74.8 kB and CPU to 22.11 ms. Requesting just n and masked private_id gave 42.8 kB, 98.3 kB and 21.64 ms. These requests change the client-visible result. Only use them when the client requests fewer fields. Both still fetched 256 hits.

The direct buffer passes a worker-owned 64 KiB direct buffer to the same native function and removes the batch copy to heap. It changes downstream binary access from ByteArrayDataInput to ByteBuffersDataInput and retains native memory per worker. The visitor variant specializes only Lucene's inherited default binaryField implementation, which always creates an owned array. It keeps the streaming callback for every overriding class and still calls the visitor for each field. The combined variant uses both. The timing runs do not count individual specialized callbacks. Direct buffers would need explicit breaker accounting and lifetime tests before production consideration.

JFR sampled a separate 512-request page window plus warmups and diagnostics in each profiled cluster. The classifier excludes each thread's first allocation event and uses stack names, with Security field processing taking precedence. In the baseline, stacks under those security frames account for roughly 1.38 GB of sampled allocation weight, compared with 0.71 GB under stream and transport frames. Arrays.copyOf, StringUTF16.compress, StoredFieldVisitor.binaryField, Jackson parsing and masking all appear. These are statistical weights across the recording, not retained memory or exact allocation counts. No FLS, DLS or masking step was bypassed. The next useful experiment is to measure duplicated source parsing per returned hit within the Security visitor, preserving the wrapped reader and all masking decisions.

## SIMD

The release build already targets x86-64-v3. The standalone search kernels used synthetic inputs with equality checks. On v3, explicit AVX2 masked integer filtering took about 9.4 microseconds versus 20.4 for the ordinary Rust loop. Plain 1 KiB escaping took 73 ns versus 1,131 ns. Escape-heavy text took 1,622 ns versus 3,464 ns. A raw 32 KiB copy took 957 ns versus 965 ns for safe copy, within the measured spread. These isolated numbers cannot be applied to the secured response, which is serialized by Java. Avoid adding unsafe copies for this path.

For 1,024 one-byte values and an inclusive range of 1 through 127, median count time fell from 204 ns in the generic x86-64 build to 35 ns on v3. On v3, visiting matching IDs took 474 ns in both the reference and optimized versions. The count-only win does not carry over to visitor work. The build comparison includes all CPU target changes, not just AVX2.

## Reproduce in a disposable sbx

Use the [attribution environment](../attribution/README.md) with the release library base32.so, three secure templates, JDK 25 and the pinned Rust toolchain. The test used six CPUs and 12 GiB. Copy this directory's Java, Python and shell files, the standalone secure_relay.rs, and the updated attribution/bench.py into /tmp/hot. Use a fresh isolated sandbox with the fixed ports free. Run from /tmp/hot with the JDK and Rust tools on PATH.

```bash
set -eo pipefail
rustc --edition 2021 --test -Dwarnings secure_relay.rs -o check-relay
timeout 15 ./check-relay
bash install.sh
bash simd.sh
DEFAULT_BUFFER=1 JFR=1 bash run-secure.sh enhanced sec timing >enhanced.log 2>&1
bash suite.sh
bash extra.sh
bash collect.sh
```

Copy out only secure-results as results. Run `python3 summarize_secure.py results` for the batch table. Do not export credentials, raw recordings, configuration, certificates or server logs. Remove the disposable sandbox afterwards. The overlay script edits benchmark copies of two Java classes in the stopped repo-sec template. The baseline mode restores the original classes. Use a fresh template after an interrupted run.
