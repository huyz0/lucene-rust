# Full-text term search on one 5M-document segment

OpenSearch reported 5,000,000 live documents, 0 deletions and 1,372,334,969 bytes. The segment was committed and searchable.

## Mean microseconds per request

| Return source | Server elapsed | Native downcalls | Outside native | HTTPS client | Worker CPU |
|---|---:|---:|---:|---:|---:|
| Yes | 328.3 | 111.6 | 216.7 | 557.6 | 437.3 |
| No | 319.7 | 111.1 | 208.6 | 536.6 | 419.2 |

The server timer starts at HTTP request receipt and stops before the REST channel sends the response. Native time sums plugin FFM calls, including transitions and any waits. It includes occasional background calls. The difference includes Java, scheduling and waits. The HTTPS client includes loopback and reading the body. Worker CPU includes transport work outside the server timer and can exceed server elapsed time.

## Native calls with source

| Call | Calls per request | µs per request |
|---|---:|---:|
| NativeCall.lendOwned | 10.000 | 54.45 |
| NativeScoreOutput.searchInto | 1.000 | 52.61 |
| NativeLimits.memoryScopeBegin.MEMORY_SCOPE_BEGIN | 2.000 | 2.59 |
| NativeLimits.memoryScopeEnd.MEMORY_SCOPE_END | 2.000 | 1.24 |
| NativeCall.lend.FREE_BYTES | 10.000 | 0.61 |
| NativeWriter.writerStats.WRITER_STATS | 0.001 | 0.07 |
| NativeLimits.memoryStats.MEMORY_STATS | 0.006 | 0.03 |
| NativeStore.storePageCacheStats.STORE_PAGE_CACHE_STATS | 0.001 | 0.02 |

## Request worker CPU with source

Across 3,920 samples, 1,056 were native, 2,841 were attributed to Java and 23 were unclassified. Estimated CPU times multiply each sample share by the unprofiled worker CPU mean. The separate profiling pass used 437.1 µs of worker CPU per request.

| Component | Samples | All CPU | Java CPU | Estimated µs |
|---|---:|---:|---:|---:|
| Native | 1056 | 26.9% | — | 117.8 |
| Netty/TLS | 786 | 20.1% | 27.7% | 87.7 |
| Security | 638 | 16.3% | 22.5% | 71.2 |
| Context | 512 | 13.1% | 18.0% | 57.1 |
| REST | 262 | 6.7% | 9.2% | 29.2 |
| Remaining core | 252 | 6.4% | 8.9% | 28.1 |
| Accelerated | 215 | 5.5% | 7.6% | 24.0 |
| Lucene | 76 | 1.9% | 2.7% | 8.5 |
| Coordination | 74 | 1.9% | 2.6% | 8.3 |
| Search | 26 | 0.7% | 0.9% | 2.9 |
| Other | 23 | 0.6% | — | 2.6 |

Each sample goes to the closest recognized frame from the leaf, including delegated library work. Netty/TLS includes socket I/O. Context includes worker queues, thread context and settings. Accelerated is the Java plugin. Lucene is Java Lucene. Coordination includes actions, transport and tasks. Other is unclassified. These estimates depend on stack attribution and do not predict savings from removing a component.

## Setup and checks

OpenSearch 3.9.0 with zeroio/OpenSearch c6a3b87f and lucene-rust 366d49be0, release with mimalloc. Security 3.9.0, demo configuration, admin over one persistent HTTPS connection, one outstanding request, one shard, no replicas. Four CPU quota, 16 GiB memory, 3 GiB JVM heap. This used the published fork baseline, excluding later local experiments.

Each document has 48 words sampled uniformly from 1,024 terms. Queries ask for the ten highest-scoring hits for one term. Document seed 42, query seed 33. OpenSearch request cache disabled. A set of 512 queries repeats after warmup. Six alternating pairs of 2,048 searches per source setting, then a separate 36,864-search profile with source. Every measured request returned ten hits and matched one server event and one accelerated query, with no increase in fallback or error counters.

Worker CPU sums Linux schedstat runtime on search, coordination and transport workers. async-profiler 4.2 used ctimer at a requested 250 µs interval. Background threads, GC and the Python client are excluded. The timing probes remained active for both passes.
