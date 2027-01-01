# Where the search time goes

One secured node, one primary shard, one segment per index, 5,000,000 live documents, top ten with source. All times are mean microseconds per request. These are single-client, warmed results. OpenSearch Security uses a demo admin identity and HTTPS on loopback.

| Workload | Client | Server | Worker CPU | Native elapsed | Outside native |
|---|---:|---:|---:|---:|---:|
| Accelerated full text | 557.6 | 328.3 | 437.3 | 111.6 | 216.7 |
| Stock OpenSearch full text | 823.8 | 563.5 | 672.7 | — | 563.5 |
| Accelerated vector | 1,335.2 | 1,053.2 | 1,155.8 | 613.2 | 440.0 |

Server elapsed runs from OpenSearch receiving the HTTP request to the REST response handoff. Worker CPU includes transport work outside that interval. The Java/native CPU split is estimated from a separate async-profiler pass. Java includes delegated system work attributed to Java callers. Client time includes Python and loopback I/O. The three columns overlap and cannot be added.

## Stock comparisons

The accelerated fork took 41.7% less server time and 32.3% less client time on the full-text workload. These are separate runs on the same machine with the same seed and mapping, indexed independently. The comparison includes different fetch and coordination paths, generated IDs and different index writers. It cannot isolate an FFI penalty. The accelerated node ran zeroio/OpenSearch c6a3b87f with lucene-rust 366d49be0. The stock node used upstream 3.9.0 at 4ee42a94, Lucene 10.5.1, the same security plugin, and timing probes only. The accelerated vector index uses the plugin's extended HNSW codec. There is no matched stock vector measurement.

| Full-text operation | Query | Fetch | Remaining | Total |
|---|---:|---:|---:|---:|
| Standalone Java Lucene on the accelerated segment | 44.5 | 160.9 | — | 205.5 |
| Stock OpenSearch server | 56.2 | 232.3 | 275.1 | 563.5 |
| Accelerated server | 52.6 | 54.5 | 221.3 | 328.3 |

The rows have different boundaries. Standalone Lucene uses IndexSearcher.search and StoredFields.document for _id and _source, with 4,019 bytes returned per request on average. It excludes HTTP, Security and OpenSearch and materializes Document objects. The figures average the final five rounds of 2,048 queries each. Stock OpenSearch times QueryPhase.execute and FetchPhase.execute. Accelerated times only the native score and ten document downcalls in those two columns. Remaining includes Java fetch, native memory management and releases, plus waits. The gap between rows does not measure pure bridge overhead.

## FFI and copies

A no-op shared library with analogous scalar and pointer arguments took 0.136 µs for a group of 25 FFM calls. A separate Java to C to trivial Java callback round trip took 0.032 µs. These are warmed microbenchmarks on the bundled JDK 25, averaged over five rounds of 500,000 iterations. They model transition cost only. The real bridge also processes arguments, manages buffer lifetimes and invokes the search engine.

In a separate warmed pass of 6,144 searches per workload with source, no calls were observed at any of the nine registered plugin upcall targets. This does not cover restricted users, remote storage, or indexing. We excluded occasional background statistics calls from the counts below.

| Per request | Full text | Vector |
|---|---:|---:|
| Java to native calls | 25 | 29 |
| Explicit FFM copies | 15 | 10 |
| Time in these copies | 1.25 µs | 1.04 µs |
| Share of server elapsed, approximate | 0.38% | 0.10% |

Full text used three scratch copies, two score and document ID array copies and ten document replay copies. Vector used six scratch copies, two batch copies and two k-NN result copies. These timings overlap the request breakdown.

The copy counters cover explicit calls to MemorySegment.copy in the plugin only. Nanosecond probes add timing overhead. They miss heap-to-heap copies, copies inside Rust, allocation, compression, TLS and kernel buffers. The full-text path copies small stored blobs into replay scratch, reads the fields into the hit visitor, then copies source into a BytesArray for each local hit. Stock Lucene and OpenSearch also materialize stored fields and serialize responses. Neither uses the accelerated FFM bridge. There is no measurement here of the difference in total memory-copy time.

The strongest batching candidate is full-text fetch. Ten individual stored-field calls consumed 54.5 µs and ten releases 0.6 µs. The former includes document lookup and decompression. Treat it as time to investigate, not a savings estimate. For vector, one native batch read took 38.3 µs and ten separate reads took 96.7 µs. With source disabled those ten separate reads and releases disappeared. Verify what each read supplies before combining them. A last-error setter ran once per vector request, even though the accelerated query and error counters showed successful execution. The trace does not establish its cause.

## Validation

For each server workload, 30,720 warmup requests preceded the final timing rounds, plus an earlier 1,024-request check. Six alternating pairs of 2,048 requests with and without source followed. CPU sampling used another 36,864 requests with source. Every response had ten hits and no failed shards or timeouts. The accelerated query count advanced once per measured request with zero additional query fallbacks or accelerated errors. This checks execution, not ranking equivalence or recall. Results do not cover restricted users, concurrency or production traffic.
