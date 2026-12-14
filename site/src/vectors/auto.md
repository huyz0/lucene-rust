# Automatic selection and cold reads

Which compression method will find the neighbours you need fastest? In [extended IVF](ivf.md), a **quantizer** turns each vector into a compact code. Smaller codes let a query scan more vectors with the same memory budget. But if the code loses detail that matters for your embeddings, the search may have to fetch more high-precision vectors to find the same ten neighbours. The fastest choice depends on both your data and where those vectors live.

With **`quantizer: auto`**, you can let the engine try the alternatives on your own vectors. You tell it whether to favour memory or disk access. It chooses a quantizer for each field in each segment and works out how much to search to reach a recall target.

## Why cold reads change the choice

IVF groups similar vectors into lists. A query scans compact codes in the closest lists to make a shortlist. It then fetches more precise vectors for those candidates and scores them again. This second step is called **reranking**.

The codes in a list sit together, but the vectors on the shortlist may be scattered across the file. When a vector is missing from the cache, fetching it requires a **cold read** from storage. Scanning a longer stretch of codes can be faster if it saves enough of those separate reads.

In our [arXiv trial](results.md), the memory setting chose [balanced PQ4](pq4.md) and reranked 250 candidates per query. The disk setting chose [BBQ](scalar.md), scanned 192 lists instead of 128 and reranked about 35 candidates. Average cold latency fell from **37.16 ms to 8.40 ms**. On queries held out of calibration, recall@10 (the share of the ten exact neighbours recovered) rose from 94.30% to 98.05%. With the data in cache, the memory setting was faster (475 µs versus 508 µs).

For [an automatic IVF mapping](ivf.md), set `method.parameters.quantizer` to `auto`. Leave `mode` unset or use `in_memory` for mostly cached reads. Set `"mode": "on_disk"` alongside the field's `type` when scattered reads often reach storage.

## What happens at a flush or merge

The writer makes the choice when it writes a new segment, either from incoming documents (a flush) or by combining existing segments (a merge). Trying several quantizers adds work at build time so queries can use the winner directly.

![Writer calibration and search-time decisions](../img/vector-auto.svg)

1. **Check the field size.** Below 10,000 vectors in this field and segment, the writer skips the comparison and uses [ERQ2, a two-bit code](rotation.md). Ten shards with 2,000 vectors each still fall below the threshold.
2. **Establish the right answers.** For the default nine-way comparison, the writer samples 128 vectors as queries. An exact scan finds each query's ten nearest neighbours, excluding the query itself. These results give every quantizer the same reference for measuring recall.
3. **Compare codes on the same data.** The writer encodes the same lists with [BBQ and OSQ2](scalar.md), [ERQ2 through ERQ4](rotation.md#extended-rabitq) and four PQ4 group widths: the three [profiles](pq4.md#choose-a-profile) and two coordinates per group. Each gets the same test queries. Library callers who disable training exclude PQ4.
4. **Find how much work each code needs.** The writer doubles the number of lists searched (the *probes*) until they contain enough exact neighbours. It then tests several limits on the number of candidates to rerank. Searching too few lists can miss a neighbour entirely. Even when the right list is included, a short rerank limit can exclude a neighbour whose code gave it a poor score.
5. **Choose the lowest estimated cost among codes that meet the recall goal.** If none qualifies, the highest sampled recall wins, with cost breaking ties. The writer saves the code choice, probe depth and rerank limit in the segment. A later merge can choose differently as the data changes.

## How the engine compares costs

The writer estimates the cost of scanning lists and fetching shortlisted vectors separately. It assigns each fetch a minimum cost so that even a small vector accounts for the work of a scattered read.

```text
cost ≈ entries scanned × code bytes × scan cost
     + candidates reranked × max(vector bytes, policy minimum)
```

The scan cost is 1 for every code the SIMD kernels score. [Faiss-style PQ](pq4.md#faiss-style-pq-on-the-extended-engine) with 8-bit labels costs 3 and other label widths 8, as measured per byte scanned. Without that weight, a 50-byte 8-bit PQ code won over 56-byte OSQ2 on fastText and searched 3.4 times slower. The automatic candidates leave 8-bit PQ out. Weighted fairly, it lost on GloVe and fastText in both modes, and training it more than doubled the build.

| Field mode | Minimum per fetch | Sample recall goal | Probe depth |
|---|---:|---:|---|
| omitted or `in_memory` | 4 KiB | 95% | calibrated |
| `on_disk` | 16 KiB | 97% | if the goal is met, try three quarters of the calibrated count, rounded up |

For example, avoiding 100 reranks of 1 KiB vectors offsets 400 KiB of extra code scans in memory mode and 1,600 KiB in disk mode. These weights estimate the trade-off. The actual bytes read depend on the storage system and cache.

Only if the winning code reaches 97% sampled recall does the disk policy try fewer probes. Otherwise it keeps the calibrated count. The writer keeps the reduced probe count only if the same sample still reaches 95% recall with the selected rerank limit. As the arXiv example shows, that can still mean more probes than memory mode uses.

## What changes at query time

Queries use the stored settings by default. Explicit probes take precedence. [Adaptive recall](tuning.md) can adjust search depth on live queries while the segment keeps its chosen quantizer.

Before enabling automatic selection, upgrade all readers for PQ4 and all writers for disk mode. Check recall on queries from your application because the writer samples indexed vectors. In the [cold-read trials](../reference/benchmarks/ivf.md#cold-rerank-reads), disk mode reduced scattered reads but increased total bytes read. If bandwidth limits your searches, compare both modes on your own storage.
