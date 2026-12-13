# Plan a fair comparison

Define the decision first. For an SLA, compare sustainable queries per second at a fixed p95 and error budget. For retrieval, match recall before comparing cost. For indexing, include refreshes and measure long enough to see merges.

## Choose the report closest to your workload

| Question | Evidence | Recheck locally |
|---|---|---|
| Is the REST path the bottleneck? | [Four baselines](../performance.md) | Shard count, security plugin and response size |
| Can I shrink heap? | [Memory and GC](../reference/benchmarks/gc-pressure.md) | Native allocations, page residency and GC pauses |
| Are filtered queries faster? | [Filtered sort](../reference/benchmarks/filtered-sort.md) | Filter selectivity and sort order |
| Is cold IVF useful? | [Cold reads](../vectors/results.md) | Cache state, storage queue and recall |
| Should I cluster tenants? | [Partition costs](../reference/benchmarks/partition-cost.md) | Tenant skew, refresh cost and active buffers |
| Can SQL replace a search request? | [SQL comparison](../reference/benchmarks/sql.md) | Compare the actual DSL and plan |

## Separate the axes

![Mean latency for cold and warm reads on two IVF datasets](../img/latency-comparison.svg)

Each row compares the same corpus under two selection policies. Blue represents the in-memory policy and green the disk policy. Within a row, shorter means lower latency. Each row has its own scale. In the arXiv run the disk policy dropped cold mean latency from 37.16 to 8.40 ms while increasing warm mean from 475 to 508 µs. On MiniLM the corresponding changes were 1.92 to 1.22 ms and 37 to 56 µs. [Underlying measurements and recall](../reference/benchmarks/ivf.md#cold-rerank-reads).

These runs measure synchronous direct reads in a Linux guest. Other reports model latency by charging a cost per simulated cache miss. Keep these series separate. Neither describes every SSD or remote store.

## Record a repeatable result

Save the commit, hardware, CPU features, memory limits, corpus version, mapping, segment count and exact request mix. Alternate baseline and candidate runs. Record warm-up separately. Publish sample counts, latency distribution, throughput, CPU, storage, errors and result differences. Keep regressions alongside wins. A lower mean can conceal a worse tail.
