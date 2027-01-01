# HNSW vector search on one 5M-document segment

OpenSearch reported 5,000,000 live documents, 0 deletions and 3,196,430,871 bytes. The segment was committed and searchable.

## Mean microseconds per request

| Return source | Server elapsed | Native downcalls | Outside native | HTTPS client | Worker CPU |
|---|---:|---:|---:|---:|---:|
| Yes | 1053.2 | 613.2 | 440.0 | 1335.2 | 1155.8 |
| No | 907.4 | 507.8 | 399.5 | 1170.7 | 1021.3 |

The server timer starts at HTTP request receipt and stops before the REST channel sends the response. Native time sums plugin FFM calls, including transitions and any waits. It includes occasional background calls. The difference includes Java, scheduling and waits. The HTTPS client includes loopback and reading the body. Worker CPU includes transport work outside the server timer and can exceed server elapsed time.

## Native calls with source

| Call | Calls per request | µs per request |
|---|---:|---:|
| NativeSearch.knn.READER_KNN | 1.000 | 456.43 |
| NativeCall.lendOwned | 10.000 | 96.67 |
| NativeDocumentBatch.fill.READ | 1.000 | 38.31 |
| NativeScoreOutput.searchInto | 1.000 | 16.45 |
| NativeLimits.memoryScopeBegin.MEMORY_SCOPE_BEGIN | 2.000 | 1.73 |
| NativeLimits.memoryScopeEnd.MEMORY_SCOPE_END | 2.000 | 1.22 |
| NativeSearch.prefetchDocuments.PREFETCH_DOCUMENTS | 1.000 | 0.91 |
| NativeCall.lend.FREE_BYTES | 10.000 | 0.64 |
| NativeCall.fail.SET_LAST_ERROR | 1.000 | 0.58 |
| NativeStore.storePageCacheStats.STORE_PAGE_CACHE_STATS | 0.001 | 0.12 |
| NativeLimits.memoryStats.MEMORY_STATS | 0.014 | 0.09 |
| NativeWriter.writerStats.WRITER_STATS | 0.005 | 0.04 |

## Request worker CPU with source

Across 10,708 samples, 5,636 were native, 5,035 were attributed to Java and 37 were unclassified. Estimated CPU times multiply each sample share by the unprofiled worker CPU mean. The separate profiling pass used 1186.8 µs of worker CPU per request.

| Component | Samples | All CPU | Java CPU | Estimated µs |
|---|---:|---:|---:|---:|
| Native | 5636 | 52.6% | — | 608.3 |
| Netty/TLS | 1083 | 10.1% | 21.5% | 116.9 |
| Context | 1025 | 9.6% | 20.4% | 110.6 |
| Security | 871 | 8.1% | 17.3% | 94.0 |
| Remaining core | 518 | 4.8% | 10.3% | 55.9 |
| REST | 457 | 4.3% | 9.1% | 49.3 |
| Coordination | 353 | 3.3% | 7.0% | 38.1 |
| Accelerated | 310 | 2.9% | 6.2% | 33.5 |
| Search | 174 | 1.6% | 3.5% | 18.8 |
| Lucene | 147 | 1.4% | 2.9% | 15.9 |
| Fetch | 97 | 0.9% | 1.9% | 10.5 |
| Other | 37 | 0.3% | — | 4.0 |

Each sample goes to the closest recognized frame from the leaf, including delegated library work. Netty/TLS includes socket I/O. Context includes worker queues, thread context and settings. Accelerated is the Java plugin. Lucene is Java Lucene. Coordination includes actions, transport and tasks. Other is unclassified. These estimates depend on stack attribution and do not predict savings from removing a component.

## Setup and checks

OpenSearch 3.9.0 with zeroio/OpenSearch c6a3b87f and lucene-rust 366d49be0, release with mimalloc. Security 3.9.0, demo configuration, admin over one persistent HTTPS connection, one outstanding request, one shard, no replicas. Four CPU quota, 16 GiB memory, 3 GiB JVM heap. This used the published fork baseline, excluding later local experiments.

Each document has a 128-dimensional vector. Extended HNSW uses L2, M=16 and ef_construction=100. Queries request k=10. Document seed 42, query seed 33. OpenSearch request cache disabled. A set of 512 queries repeats after warmup. Six alternating pairs of 2,048 searches per source setting, then a separate 36,864-search profile with source. Every measured request returned ten hits and matched one server event and one accelerated query, with no increase in fallback or error counters.

Worker CPU sums Linux schedstat runtime on search, coordination and transport workers. async-profiler 4.2 used ctimer at a requested 250 µs interval. Background threads, GC and the Python client are excluded. The timing probes remained active for both passes.
