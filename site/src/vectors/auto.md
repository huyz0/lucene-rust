# Automatic selection and cold reads

Extended IVF scans compact codes to make a shortlist, then reads a more precise copy of each finalist to rank the results. On cold storage those scattered reads can cost more than scanning a longer list in sequence. With `quantizer: auto`, the writer tests several representations and prices the two stages separately. The disk policy puts more weight on fetching finalists.

Follow one segment through the diagram. Its codes stay fixed until it is rewritten, while a query can change how much of the segment it searches.

![Writer calibration and search-time decisions](../img/vector-auto.svg)

## What happens at a flush or merge

Here recall@10 measures how many of the ten exact neighbours the search recovers. The writer uses the sample to choose settings. Measure recall again on your own queries before relying on those settings.

1. Count vectors in this field of the output segment. Below 10,000 the default factory uses [ERQ2, a two-bit code](rotation.md). Ten shards with 2,000 vectors each cannot pool their counts.
2. Train [candidate representations](codes.md) on the same clustered field. Compare [BBQ and OSQ2](scalar.md), [ERQ2 through ERQ4](rotation.md#extended-rabitq) and the three [PQ4 profiles](pq4.md#choose-a-profile). A library caller disabling training excludes PQ4.
3. For the usual eight-way comparison, sample 128 queries from the data. Exclude the query vector itself and compute exact top tens. Double the number of probes until the lists cover enough true neighbours, then test bounded rerank caps.
4. Among candidates reaching the goal, minimise estimated cost. If all miss it, take the highest sampled recall and use cost to break a tie. The segment records the winner and calibrated depths. Later merges can choose differently.

```text
cost ≈ entries scanned × code bytes
     + candidates reranked × max(vector bytes, policy minimum)
```

| Field mode | Minimum | Selection goal | Probe depth |
|---|---:|---:|---|
| omitted or `in_memory` | 4 KiB | 95% | calibrated |
| `on_disk` | 16 KiB | 97% | try ceil(¾ × calibrated) after reaching the goal |

Disk selection keeps the reduced depth only if the same sample still reaches 95% with the selected cap. It can finish with more probes than memory mode because each starts from a different calibration. The 16 KiB figure prices a scattered read. It changes neither physical alignment nor cache residency.

## What changes at query time

The stored defaults apply without a requested depth. [Adaptive recall](tuning.md) can refine search work on live queries without rewriting codes. Explicit probes take precedence. Upgrade all readers for PQ4 and all writers for disk mode before enabling it. The [cold experiment](../reference/benchmarks/ivf.md#cold-rerank-reads) measured fewer random reads and more total bytes. A bandwidth-limited device can reverse the latency gain.
