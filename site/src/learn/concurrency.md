# Parallelism and SIMD

A client request can fan out to several shards. Each shard may have several segments and each segment exposes contiguous blocks of data. These levels have different costs. Concurrent requests compete for worker time and memory. Vector instructions operate on several values in one block on a single core.

## Isolate the bottleneck

1. Run one client against a fixed index. Record the number of shards, live segments, CPU time and wall time. Warm the same query distribution that will be measured.
2. Raise clients while keeping the query mix fixed. If throughput stops growing and p99 rises, check queueing and storage before increasing concurrency again.
3. Repeat on a separate copy with a different segment count. Many small segments increase per-leaf setup. A large merge can change compression and locality too.
4. For a kernel comparison keep the same input bytes and target architecture. Record detected CPU features, compiler profile and tail lengths. Short postings can spend most of their time outside the vectorised loop.

The [AVX-512 report](../reference/benchmarks/fts-avx512.md) isolates text kernels. [PQ4](../vectors/pq4.md) uses small query lookup tables instead. A speedup inside either loop matters only in proportion to the time the request spends there. If a loop takes 20% of a request, doubling its speed reduces total time by 10% before other costs.

To separate CPU time from waiting for index pages, [compare the storage paths](storage.md).
