# Direct search spike handoff

The [plugin follow-up](layers/cloud/plugin/README.md) measures visitor replay, hit allocation, query encoding, source-disabled reads and buffer ownership against stock.

The [cloud fetch follow-up](layers/cloud/README.md) explains why single-shard searches still made one native read per hit and measures deferred batching. The earlier results below are unchanged.

Checkpoint on `huy/direc-spike` from `20979b9e2`. Keep the base revision available for comparisons. This branch is experimental. The replacement has not met the requirement to beat standard accelerated search across every representative workload on throughput, tail latency, allocations and peak memory.

The [secured fetch follow-up](layers/secured-fetch/README.md) tests the first item below on the same standard-engine index. The original checkpoint and layer measurements predate this change.

## Resume here

1. **Restore native fetch under Security in the comparison.** Extend [the fixture](layers/fixture.py) to compare a standard index against an accelerated-engine index while preserving the Security reader. Verify segment hashes whenever the engines can share a snapshot. Otherwise label it a separate experiment. Assert native query and fetch counters separately. Validate source, IDs, totals, ordering, denied access, DLS, FLS and masking against stock before measuring. Never unwrap the reader to force a fast path.
2. **Profile the uncached count regression.** Keep both segment cache budgets at zero. Measure reader acquisition, query encoding, live-doc handling, postings and point intersection, then search-context and task overhead. Use separate instrumented forks. Add sparse multi-segment shapes alongside the single-segment control.
3. **Recheck under distribution.** Repeat the [replica and cancellation tests](cluster-pressure.md) with backpressure and verify task cleanup, retries, partial failures, breaker accounting and peak memory. Keep Java transport. Treat client streaming and the task lifetime through final delivery as open release work.
4. **Before merging**, reconcile with current main and run the full repository gate and semantic review on a sufficiently large capped environment. The disposable sbx had less free space than the gate requires and was removed. No release approval is implied by this checkpoint.

## Evidence to use

- [Four-layer comparison](layers/README.md) is the primary result. At 64 clients, 100-hit throughput relative to sequential Java was 4.27× standalone and 2.84× through FFM. Against stock it was 0.98× inside OpenSearch and 0.83× over HTTPS. The secured standard index recorded zero native fetches. Boolean counts were 0.98× standalone and 0.60× inside OpenSearch. The single-shard test used an authenticated reader without field or document restrictions.
- [Security and networking](secure-network/README.md) covers the separate restricted-reader trials. The loopback relay preserved encrypted traffic but changed the peer address. It did not produce a consistent win. Keep it out of production. Unary gRPC worked and the bundled streaming search RPC returned UNIMPLEMENTED.
- [Phase attribution](attribution/README.md) and [policy experiments](experiments/policy.md) identify source handling, field filtering and serialization costs. Profiling affected timings. Avoid treating instrumented worker times as an end-to-end waterfall.
- The old DirectSearch shortcut was removed in this worktree. Use the baseline revision to reproduce the legacy path. Its local 100-hit measurements do not describe the secured distributed path.
