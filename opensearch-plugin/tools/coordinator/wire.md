# Borrowing JSON and chunked search responses

See [socket transport experiments](transport.md) for direct serialization,
gather writes, adaptive chunk sizes and first-body-byte latency.

The [allocation profile](#allocation-profile) records the optimized results.
Earlier tables give the original baseline.

Run from the worktree root on Windows or Linux with JDK 25, the pinned Rust
toolchain, Python 3.11+ and a fresh output directory.

```sh
python opensearch-plugin/tools/coordinator/build.py ../opensearch-serverless --allocations
python opensearch-plugin/tools/coordinator/wire.py /path/to/lucene-core-10.5.1.jar /path/to/jackson-core-2.22.3.jar --out target/wire-test
```

[build.py](build.py) copies serverless REST and JSON sources into target/coordinator-stream
to expose private APIs locally. This run used serverless 681adfdcf and Windows x64.
[wire.py](wire.py) saves raw samples per engine, mode and round. It runs two rounds
in opposite order and reports the mean of the two medians. Treat these as exploratory
single-client measurements. The JVM uses a 256–512 MiB heap, two active processors,
batch compilation and the vector module.

## Request decoding

Each cell gives nanoseconds per parse including term construction, followed by
allocated bytes. Each round has 21 timed batches of 16,384 parses cycling eight
values after warmup. Both implementations check the resulting decoded terms.

| Term | Jackson | Borrowing | SIMD trial |
|---|---:|---:|---:|
| One digit | 367 / 984 | 205 / 0 | 211 / 0 |
| 241 ASCII bytes | 718 / 2,184 | 397 / 0 | 194 / 0 |
| 221 UTF-8 bytes | 1,167 / 1,944 | 421 / 0 | 229 / 0 |
| Escape-heavy | 853 / 1,600 | 972 / 255 | 1,121 / 255 |

The [Rust adapter](wire.rs) borrows unescaped text and copies the term once
into a reusable 256-byte query buffer. Java constructs a fresh Lucene term.
This measures each strategy including reuse. The [SIMD trial](scan.rs) uses
memchr2 and simdutf8 with a control-byte check when at least 32 bytes remain.
Escapes fall back to the original reader. The trial adds no unsafe blocks.
Keep it isolated for now. The short and escaped cases show no improvement.

## Response delivery

Eight local Java-written single-segment shards with 4,096 documents each.
Both engines parse the same preloaded bucket term query, search sequentially,
merge, fetch stored JSON with a 1 KiB label and emit a simplified HTTP/1.1 JSON
response. Rust uses the scalar borrowing reader throughout this test.
A one-byte trigger starts each request on an established loopback connection.
Timing ends when Python reads the complete response, including chunk decoding.
The driver checks framing, totals, ordered hits, float score bits and sources
outside the timer and checks repeat responses for byte stability. Each round
uses three warmups and 15 timed responses per size.

| Mode | Engine | 10 hits ms | 256 hits ms | 4,000 hits ms | Worker peak MiB |
|---|---|---:|---:|---:|---:|
| Buffered | Java | 0.580 | 2.058 | 34.41 | 359.20 |
| Buffered | Rust | 0.216 | 1.437 | 20.30 | 17.46 |
| Chunked | Java | 0.475 | 2.212 | 37.57 | 274.46 |
| Chunked | Rust | 0.217 | 2.115 | 32.87 | 9.35 |
| Batched chunks | Java | 0.394 | 2.022 | 24.95 | 275.01 |
| Batched chunks | Rust | 0.146 | 1.031 | 11.20 | 9.27 |

For the 4,475,841-byte body the buffered implementation grows to 8 MiB
plus 8 KiB scratch in Rust. Chunked uses an 8 KiB body buffer. Batching adds
32 KiB at the socket in both languages. These capacities exclude search state,
runtime and OS buffers. Worker peak averages process high-water marks over
the two rounds, including warmup, mapped pages and JVM overhead across all sizes.

| 4,000 hits | Java in-process ms | Rust in-process ms | Java allocated B | Rust allocated B |
|---|---:|---:|---:|---:|
| Buffered | 17.45 | 8.72 | 45,273,976 | 51,537,195 |
| Chunked | 19.97 | 3.12 | 28,544,064 | 34,768,171 |
| Batched chunks | 16.72 | 3.72 | 28,544,064 | 34,768,171 |

In-process samples include parsing through framing into a discard sink.
Both chunked rows exercise identical code here, so the difference reflects
run variability. The extra buffer applies only to loopback. Allocation volume
uses one warmed in-process request via ThreadMXBean or a separate Rust build
with allocation-counter. It excludes socket I/O and reusable buffers and counts
temporary allocations even after release. The initial Rust version allocated
about 22% more than Java on large streamed pages.

## Allocation profile

Run the commands above with a new output directory. Add `--batched-only`
to wire.py to focus on the 8 KiB chunk writer and 32 KiB socket buffer.
Each worker measures search including shard reduction separately, then visits
stored fields from a prepared page into a discard sink. The phases exclude
query parsing, hit JSON formatting and HTTP framing. They are independent
samples, so the phase totals can differ from the full request.

Allocated bytes per warmed 4,000-hit request on the same workload

| Build | Search and merge | Stored fetch | Full request | Fetch allocations |
|---|---:|---:|---:|---:|
| Java | 505,032 | 27,071,816 | 28,544,448 | unmeasured |
| Rust before changes | 423,712 | 34,344,459 | 34,768,171 | 473 |
| Rust with adjacent chunk reuse | 423,712 | 2,541,131 | 2,964,843 | 77 |
| Rust final | 292,704 | 1,392,603 | 1,685,307 | 64 |

The old stored run allocated a new payload vector for each newly inflated
small chunk. Each run now reuses its one chunk's storage across dense reads,
including after a gap. It still validates each new header and decoded length.
The first allocation is exact. Subsequent growth rounds up to a 4 KiB boundary
within the 1 MiB limit. Sliced and oversized chunks use the existing document
path. Compression format and the number of bytes requested from each chunk
are unchanged. The merge heap now emits selected hits directly, reserving at
most the available hits after the offset. This saves 131,008 bytes for 4,000
hits. Both changes operate in the shared Rust crates.

Final batched results from the full paired run

| Hits | Java loopback ms | Rust loopback ms | Java in-process ms | Rust in-process ms | Java allocated B | Rust allocated B |
|---:|---:|---:|---:|---:|---:|---:|
| 10 | 0.351 | 0.171 | 0.092 | 0.024 | 177,888 | 128,865 |
| 256 | 1.995 | 0.673 | 0.949 | 0.158 | 1,978,016 | 306,437 |
| 4,000 | 28.702 | 12.678 | 13.539 | 1.778 | 28,544,448 | 1,685,307 |

Mean worker peak was 274.35 MiB for Java and 9.68 MiB for Rust. The initial
profile run measured 274.46 and 9.26 MiB respectively. Retaining storage
cuts allocation traffic while keeping a chunk live across gaps. The large
page took 18.57 ms in Rust and 35.23 ms in Java in the initial profile run.
Host load varied between runs. Use the paired timings within each run and
avoid inferring a precise before/after latency improvement.

## Scope

This experiment covers a restricted term grammar and local shards. It excludes
request transport, plugin dispatch, security, remote shards, cancellation and
concurrent slow clients. It measures completion latency only. Check time to
first byte and backpressure before adopting the socket buffer in a serving path.
