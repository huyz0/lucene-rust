# Rust source reuse after authorization

**Keep the existing fetch path for this workload.** The spike kept the original Rust document buffers through assembly of the OpenSearch response. The HTTPS transport packaged with Security requested a heap representation once per response. Avoiding short per-hit copies did not pay for retaining and assembling the buffers.

## Final paired comparison after cancellation cleanup

Each mode used 8,192 timed requests at each size. Both modes ran in one JVM with the on/off switch. The off mode uses the original fetch behavior. See the [final CSV](revised/paired.csv) and [paired analysis](revised/paired.txt).

| Hits | Mean HTTPS off → on | p95 off → on | JVM heap per request off → on | Pairs faster |
|---:|---:|---:|---:|---:|
| 10 | 536.6 → 552.7 µs | 680.7 → 716.4 µs | 121.4 → 127.5 KiB | 5/16 |
| 100 | 1,239.3 → 1,247.1 µs | 1,395.2 → 1,395.6 µs | 279.9 → 345.4 KiB | 8/16 |

Mean changes were +3.0% and +0.6%. The paired 95% bootstrap intervals for extra time were −4.0 to +36.9 µs and −15.5 to +33.3 µs. Neither showed a reliable speedup. Heap allocation increased 5.0% and 23.4%. The avoided fetch copies took 0.66 and 4.29 µs. All 16,384 enabled responses were composed and materialized. Outstanding native bytes returned to zero.

The separate revised JVM was 2.5% and 5.9% faster than pooled original baseline JVMs. That improvement did not reproduce in the paired test. See [methods](method.md) for the effect of run order and different JVM histories.

## Initial same-JVM comparison

One segment, 5 million documents, read-only account, full source, TLS 1.3. Each cell includes 8,192 measurements. The on/off build uses the initial loan implementation, before explicit cleanup for cancelled merges.

| Hits | Path | HTTPS mean µs | Median µs | p95 µs | Server mean µs | JVM heap KiB/request |
|---:|---|---:|---:|---:|---:|---:|
| 10 | Off | 586.4 | 548.7 | 802.1 | 347.7 | 121.7 |
| 10 | On | 604.1 | 562.6 | 815.8 | 357.7 | 127.3 |
| 100 | Off | 1,350.4 | 1,280.5 | 1,691.3 | 1,041.6 | 282.9 |
| 100 | On | 1,394.3 | 1,294.5 | 1,825.7 | 1,063.8 | 345.8 |

- Top 10 averaged 17.7 µs slower. The exploratory 95% paired block bootstrap interval was −2.4 to +37.9 µs. Seven of 16 pairs improved.
- Top 100 averaged 44.0 µs slower. The interval was +16.9 to +67.9 µs. Four of 16 pairs improved.
- In separate JVMs with the original accelerated-core-3.9 binaries as control, the initial prototype averaged 6.8% slower at 10 and 6.1% slower at 100. See [individual runs](summary.csv).

## Where the copy moved

```text
Authorized local fetch
  Rust document allocations (one per hit)
     ↓ borrowed read-only views
  SearchHit and JSON framing
     ↓ response holds native allocations
  DirectResponseBytes
     ↓ Security's bundled Netty4Utils calls iterator()
  One contiguous heap array for the whole response
     ↓ HTTPS encryption and socket I/O
  Client
```

The baseline replay copies consumed 0.64 µs and 4.32 µs per request in the paired test. The prototype eliminated 10 or 100 such copies but still made one full response materialization per request, about 4.8 or 46.4 kB. It also built per-hit views and release callbacks and copied framing to a direct buffer. The experiment cannot attribute the regression to any single operation. The smaller number of copy calls does not establish fewer total bytes moved.

## Correctness and lifecycle

The 512-query result hashes matched at both sizes. The read-only user received 403 for both an attempted update and an out-of-scope index search. A separate restricted fixture verified document filtering, field exclusion and masking on term and vector requests. Source-disabled and source-exclusion checks passed.

An early-close test initially left 296,848 bytes live after two seconds. The revised patch explicitly closes loans for merges that do not deliver a response. With the fix, 120 connections including 40 early closes produced 103 composed responses, 110 closed loan groups and zero outstanding loan bytes after two seconds. A group can close before composition. This check does not establish production safety.

## Files

- [Method, scope and limitations](method.md)
- [Paired run](paired.csv) and [paired block analysis](paired.txt)
- [Revised build and original controls](fixed.csv)
- [Revised OpenSearch patch](opensearch.patch) and [revised accelerated-search patch](plugin.patch)
- Samples, checks and patch variants are stored in this directory.

The patches are relative to the two recorded commits and use the existing benchmark probe. The earlier spike worktrees were left alone. The plugin patch targets accelerated-search. Security and its bundled Netty dependencies stayed unchanged.
