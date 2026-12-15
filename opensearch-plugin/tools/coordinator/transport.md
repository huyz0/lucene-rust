# Socket transport experiments

The [concurrency benchmark](concurrency.md) compares the direct 32 KiB
writer under 1, 8, 32 and 64 clients with immediate and delayed reads.

Run from the root of the coordinator worktree with JDK 25 and the [wire benchmark](wire.md) dependencies.

```sh
python opensearch-plugin/tools/coordinator/build.py ../opensearch-serverless --allocations
python opensearch-plugin/tools/coordinator/wire.py /path/to/lucene-core-10.5.1.jar /path/to/jackson-core-2.22.3.jar --out target/wire-transport --transport
```

## What changes

* **Batched** uses the existing 8 KiB chunk writer and a 32 KiB socket buffer.
* **Vectored** uses 32 KiB payloads. Rust sends the header, payload and trailer as slices via `write_vectored`. Java uses `SocketChannel.write(ByteBuffer[])`. Each retries partial writes.
* **Direct** writes JSON into one reusable 32 KiB payload buffer with room for framing. Rust uses a byte vector and Java uses a direct NIO buffer. Both fill in the chunk length and append the trailer before sending. This avoids a second staging buffer. Stored source still gets copied into the payload, and the kernel can copy it again.
* **Large** uses the same direct writer with 128 KiB payloads.
* **Adaptive** starts each response at 8 KiB and doubles the next chunk after a full one up to 128 KiB. **Adaptive32** caps growth at 32 KiB. Both reserve their maximum capacity up front. They adapt to bytes produced and do not measure network congestion.

All paths send HTTP/1.1 chunked responses over one blocking loopback connection per size with TCP_NODELAY. Each engine uses the same preloaded term query, eight local Java-built shards and stored JSON. The [Rust writer](transport.rs) and [Java writer](NetworkFrame.java) use matching five-digit hexadecimal lengths. Each response is checked for complete delivery, stable bytes within each worker, equivalent ordered hits, totals, source and float score bits across engines and modes.

## Reading the measurements

On Windows x64 the driver runs two rounds in opposite order. It reports the mean of the round medians, with 3 warmups and 15 timed responses per size per round. Time starts when Python triggers the request. First byte means the first decoded JSON byte after HTTP headers and chunk framing. Completion includes the client reading and dechunking the remaining body. The client assembles the two pieces and verifies the response after timing. This differs from the earlier single-read client, so use the batched control from this run.

Allocated bytes cover a separate warmed socket request including search and fetch. Java uses ThreadMXBean for thread heap allocations. Rust uses a separate instrumented executable with allocation-counter. Neither counts preallocated buffers or kernel storage. Capacity includes reusable framing space. Worker peak includes startup, JVM overhead, mapped pages and all three sizes, excluding the client. Peak measurements are averaged over two fresh processes per mode.

These are single-client local measurements. No TLS, compression at the HTTP layer, OpenSearch routing, remote shards, concurrent clients or slow-reader backpressure were tested.

## Results

Full six-mode run, with times in milliseconds. First byte is for the 4,000-hit page. Allocation covers the entire 4,000-hit socket request and is in bytes. Peak is in MiB.

| Mode | Engine | 10 hits | 256 hits | 4,000 hits | First byte | Buffer B | Allocated B | Peak |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| batched | java | 0.479 | 2.207 | 27.023 | 1.141 | 40960 | 28544448 | 274.16 |
| batched | rust | 0.227 | 0.970 | 12.016 | 0.752 | 40960 | 1685307 | 9.55 |
| vectored | java | 0.384 | 2.001 | 27.625 | 1.250 | 32861 | 28505064 | 274.09 |
| vectored | rust | 0.233 | 0.976 | 9.547 | 0.680 | 32854 | 1685307 | 9.55 |
| direct | java | 0.273 | 2.116 | 25.892 | 1.136 | 32861 | 28505064 | 274.49 |
| direct | rust | 0.233 | 0.640 | 8.258 | 0.575 | 32861 | 1685307 | 9.55 |
| large | java | 0.289 | 2.305 | 26.805 | 1.574 | 131165 | 28505064 | 274.65 |
| large | rust | 0.186 | 0.652 | 8.581 | 0.690 | 131165 | 1685307 | 9.65 |
| adaptive | java | 0.377 | 2.185 | 26.373 | 1.039 | 131165 | 28505064 | 274.03 |
| adaptive | rust | 0.238 | 0.860 | 9.254 | 0.571 | 131165 | 1685307 | 9.7 |
| adaptive32 | java | 0.320 | 2.062 | 25.058 | 0.875 | 32861 | 28505064 | 274.78 |
| adaptive32 | rust | 0.221 | 0.699 | 8.686 | 0.554 | 32861 | 1685307 | 9.53 |

The direct 32 KiB path delivered the fastest large Rust response in this run and retained about 20% less writer space than the original batcher. Adaptive32 returned the first byte slightly sooner at 4,000 hits. The difference was only 21 µs. In Rust all modes allocated 128,865, 306,437 and 1,685,307 bytes per warmed socket request for the three sizes. Java's new writers used 177,744, 1,975,496 and 28,505,064 bytes. Most allocation comes from search and fetch.

A preceding two-round run of the five original modes measured 13.16 ms for batched Rust and 13.11 ms for direct Rust at 4,000 hits. Java measured 33.50 and 30.78 ms respectively. The later six-mode run showed a bigger difference, and the in-process timings also varied substantially across runs. The memory saving is consistent. Treat the latency ranking as preliminary. Direct 32 KiB is the simplest candidate for a concurrent trial. Neither the larger buffer nor the extra gather machinery showed a consistent reason to prefer it.
