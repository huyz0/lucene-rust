# Plan a fair comparison

Decide what would justify a change before you run the benchmark. For a service with a latency target, compare how many queries per second each configuration sustains at the same 95th-percentile latency and error rate. For retrieval, match recall before comparing cost. For indexing, include refreshes and measure long enough to see merges.

## Choose the report closest to your workload

| Question | Evidence | Recheck locally |
|---|---|---|
| Is the REST path the bottleneck? | [Four baselines](../performance.md) | Shard count, security plugin and response size |
| Can I shrink heap? | [Memory and GC](../reference/benchmarks/gc-pressure.md) | Native allocations, page residency and GC pauses |
| Are filtered queries faster? | [Filtered sort](../reference/benchmarks/filtered-sort.md) | Filter selectivity and sort order |
| Is cold IVF useful? | [Cold reads](../vectors/results.md) | Cache state, storage queue and recall |
| Should I cluster tenants? | [Partition costs](../reference/benchmarks/partition-cost.md) | Tenant skew, refresh cost and active buffers |
| Can SQL replace a search request? | [SQL comparison](../reference/benchmarks/sql.md) | Compare the actual DSL and plan |

## How often are your reads cold?

In IVF trials on arXiv and MiniLM, the disk policy reduced mean latency for cold reads relative to the in-memory policy. For warm reads the in-memory policy was faster. Replay your own mix before choosing a policy. Compare bars within each row because the scales differ.

![Mean latency for cold and warm reads on two IVF datasets](../img/latency-comparison.svg)

Blue shows the in-memory policy and green shows the disk policy. [Underlying measurements and recall](../reference/benchmarks/ivf.md#cold-rerank-reads).

These runs measure synchronous direct reads in a Linux guest. Other reports model latency by charging a cost per simulated cache miss. Use the simulated results to explore a change in read cost and the direct measurements to compare the two policies on the tested device.

## Record a repeatable result

Save the commit, hardware, CPU features, memory limits, corpus version, mapping, segment count and exact request mix. Alternate baseline and candidate runs. Record warm-up separately. Publish sample counts, latency distribution, throughput, CPU, storage, errors and result differences. Keep regressions alongside wins. A lower mean can conceal a worse tail.
