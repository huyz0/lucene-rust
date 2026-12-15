# Search optimisation experiment plan

## Decision

Which changes reduce end-to-end cost while keeping the standard OpenSearch search action, Java HTTP transport, Security plugin, shard retries, cancellation and partial-result semantics? Keep the coordinator-spike worktree as the source. Do not enable a candidate globally based on a kernel benchmark.

## Experiments

1. Attribute elapsed time, JVM allocation, native allocation and copying. Separate JSON parsing, query encoding, native execution, sorted results, reduction, fetch, JSON generation and delivery. Use JFR where available. Contrast fast and throttled clients, secured and unsecured runs.
2. Compare per-hit vectors, direct bounded output and borrowed field slices. Include a reusable request buffer, a safe copy and an isolated checked unsafe copy. Verify lengths, order, oversize values and cancellations.
3. Compare Java per-hit objects with flat primitive arrays and late materialisation. Test per-shard scratch reuse and request-scoped allocation. Preserve sort ties, pagination and ownership.
4. Compare scalar and SIMD range filtering including sparse masks and tails. Compare scalar and SIMD JSON scanning and escaping on plain, escaped and UTF-8 data. Keep all speculative kernels in the experiment harness.
5. Check the combined candidates against Java on the same data. Record throughput, p95, p99, peak RSS and allocations when available. Separate isolated kernel evidence from real node measurements and earlier runs. Report missing instruments, regressions, fallbacks and negative results.

## Boundaries and acceptance

Use sbx, one heavy job at a time, and preserve 500 GB on D:. No OpenSearch core changes, raw-source shortcuts around field security, or production transport changes. Use checksums or exact differential comparisons before timing. Keep optimisations experimental unless every representative workload improves across all release metrics. Rank follow-up work using measured end-to-end impact and uncertainty.
