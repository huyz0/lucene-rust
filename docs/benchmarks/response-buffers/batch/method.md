# Batch ownership experiment

## Data and workload

- The original accelerated full-text index has one primary shard, one searchable segment named _b, generation 11, with 5,000,000 live documents and zero deletions. The original corpus uses 48 tokens sampled from a vocabulary of 1,024. A persistent loopback HTTP/1.1 client requests the top 10 or 100 complete hits for seeded term queries. Request caching is disabled.
- For 4, 8, 16 and 64 KiB variants, a Lucene StoredFieldsWriter rewrote every stored source with a JSON pad field containing repeated p characters. No postings, indexed text, document IDs, scores or rank order changed. Only the three stored-field files differed. The pad is not indexed. The original ~400 B corpus was measured separately. A clone with the Security plugin uses verified HTTPS and a temporary user granted the read action group on fts only. A second isolated clone omits the Security plugin completely and binds plain HTTP to loopback. Neither exposes a public endpoint.
- The same 3 GiB Java heap, JDK 25, 4 CPU quota, OpenSearch accelerated-core-3.9 c6a3b87f and accelerated-search 366d49be0 were used throughout. Both JVMs in a pair use the same source data. Each size and connection type gets a fresh JVM. Use within-JVM comparisons for attribution. The HTTP versus HTTPS comparison includes TLS, the different search paths, and security.
- One control uses the existing fetch path inside an instrumented build, including the native REST shortcut's original 8 KiB threshold where applicable. Neither experiment is a benchmark of stock upstream Lucene. No response-body compression was requested. No benchmarks overlapped compilation or segment rewriting.

## Experiments

The first experiment uses the unchanged Security distribution with its original dependencies. The standard secured search action authorizes requests first. It hands the response to a Netty helper that calls BytesReference.iterator(), gathering every direct response into one heap array. Plain HTTP uses the fork's transport, which retains direct components.

| Mode | Original transport experiment | Explicit pool experiment |
|---|---|---|
| 0 | Existing accelerated behavior | Existing accelerated behavior |
| 1 | Force per-hit native leases | Caller-owned, Netty-allocated page |
| 2 | Rust-owned page | Rust-owned page |
| 3 | Rust-owned page copied at fetch | Rust-owned page copied at fetch |

One Rust call visits the hits in rank order and emits length-prefixed document frames. The JVM still calls the authorized stored-fields reader for each hit. It validates document order, reader, segment and frame bounds and borrows slices. The prototype is limited to one local leaf with full source. It does not change which users or documents are authorized. Native batch ownership gives one externally owned allocation and one free per page. The internal Rust vector may grow or shrink. This is not a count of every allocator call. The 16 MiB output cap, 256-hit bound, memory accounting and cancellation checks limit the prototype. The separate source lease has a 128 MiB adoption budget. An unsupported batch can fall back, which is checked in the counters. The per-hit control also forces small sources through the lease path. The copied batch retains a page during fetch and sends heap source through the usual serializer. These are end-to-end alternatives, not a microbenchmark of the allocator in isolation.

## Timing and interpretation

After validating returned hits, each case warms both queries and fetch. Within each top-k case, twelve balanced rounds rotate all four modes with equal appearances in each position. The same query sequence is used in every mode within a round. A short untimed lead-in precedes each timed block. For small results there are more requests per block to limit the total transfer volume of large requests. The exact sample count is listed in the CSV. The client timer includes sending headers through reading the entire body and excludes JSON decoding. The semantic checks are separate from timed samples.

Mean, median and p95 are pooled request latencies. JVM heap allocation is the change in total thread-allocated bytes, covering the block plus a sample request, divided by that count. It includes background work and excludes native memory. Counters measure explicit operations, not every copy. Asynchronous frees can cross block boundaries. Live tracked native bytes were checked after each size.

Paired differences use the 12 round means. Exploratory intervals resample these differences with replacement 5,000 times using a fixed seed. They are 2.5th to 97.5th percentiles in microseconds. Negative changes mean faster or less allocation. These are small samples of rounds with potential serial dependence, no multiple-comparison adjustment and residual JIT and GC variability. A crossover is a candidate range between tested sizes. A single point does not define a threshold.

## Limits

Large padding compresses unusually well. The experiment measures the effect of expanded stored source and response size while holding search ranking fixed. It is not representative of the disk or network compression behavior of arbitrary user data. The operating-system page cache, TLS provider and network path differ from a production cluster. No general guarantee is made for unrestricted concurrent clients, plugins retaining search hits, multiple serializations, alternate response formats, mixed sizes or multi-shard search. An uncomposed group may rely on a cleaner if normal ownership transfer never happens. Treat the changes as test-only patches.

## Netty experiment

The JVM reported zero default direct arenas and an UnpooledDirectByteBuf for a direct allocation. The second run explicitly creates a Netty PooledByteBufAllocator with one direct arena, 8 MiB chunks and no thread caches. It verifies the allocator supports pooling, checks for one contiguous direct NIO view and counts consecutive reuse of the same starting address. This is a dedicated allocator in the transport module. It does not borrow the channel's inbound buffer.

The transport lends a writable view to the plugin. The existing Rust fill API was extended to accept up to 256 documents and 8 MiB. The first capacity estimate uses 640 bytes per hit. Later calls use the observed average frame size plus 96 bytes. An incomplete page is discarded, the estimate increases, and a Rust-owned page supplies the response. Warm-up includes these retries. Each timed pooled request is asserted to have one successful fill and zero calls for a Rust-owned page. The short-write path can temporarily charge both capacities to the adoption budget. This simple global estimator needs further work for mixed sizes.

The Rust codec can use growable scratch for decompression across documents or sub-blocks. Stored-field offsets delimit the serialized document. They do not give the exact length of the eventual HTTP body. The output sink copies selected fields into the loan. Java uses read-only slices with a shared lifetime. Metadata and JSON punctuation remain separate. A response or transport release ultimately returns the page. Native decoding, HTTP framing, HTTPS encryption, networking and per-hit wrappers still cost work.

The secured clone uses the fork builds of transport-netty4-client and opensearch-netty4 in the Security installation. The opensearch-security implementation JAR is byte-identical. This demonstrates one working combination. Both libraries were swapped together for timing. See the separate dependency check below. A distributable build would need a compatible dependency set, classloader checks and integration testing. The default mode in this second experiment also runs with aligned jars. Comparing the two experiments directly cannot isolate the effect of packaging.

## Reading the files

- Open report.html locally. Switch experiments, connection, hit count, response owner and control. For the incremental effect of pooling, select Netty pool and compare with native batch.
- The top-level tables and patches cover the original dependencies. The pool directory contains the second experiment as a separate set of changes against the same bases. Do not stack the two patch sets. Each experiment includes summary.csv and comparisons.csv. The raw subdirectories contain block timings, hit hashes and segment metadata.
- The patches depend on the instrumented distribution and probe hooks. Raw observations and analysis scripts are included for offline analysis.

## Dependency isolation after timing

A separate HTTPS check kept Security's original transport-netty4-client while replacing only opensearch-netty4. The direct wrapper worked, but the disconnect check failed. The matching client contains changes to Netty4HttpChannel, Netty4HttpResponse and pipelining, including releaseBeforeSend. The utility library handles the direct components in Netty4Utils. Keep both compatible. A two-second observation does not establish whether retained bytes would eventually be reclaimed.

| Security installation | Composite responses | Gathered to heap | Live tracked bytes after 2 s |
|---|---:|---:|---:|
| Original dependencies, Rust batch | 105 | 105 | 0 |
| Both matched, Netty pool | 100 | 0 | 0 |
| Only utility matched, Netty pool | 107 | 0 | 10,928,038 |
| Both matched again, Netty pool | 98 | 0 | 0 |

Each check opened 120 HTTPS connections with six workers and 40 early closes. The disconnect timing determines how many responses reach composition. This stress check used the administrative test connection. The timed HTTPS workload used a separate read-only user. Other tests used a restricted user for DLS, FLS and masking. Zero live tracked bytes means the lease counter returned to zero. Netty may retain reusable arena memory. The two post-timing checks ran during the native test build and contribute no performance samples.
