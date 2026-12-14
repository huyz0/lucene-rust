# Cold-read benchmark explorer

Does reducing random reads help your workload? Compare the memory and disk policies for [automatic IVF selection](auto.md) on the same corpus, then filter the [cold IVF trials](../reference/benchmarks/ivf.md#cold-rerank-reads) by the recall you need. Cold times are in milliseconds and warm times in microseconds.

<form class="vector-tool">
<label>Corpus <select name="corpus"><option value="">All</option><option>arXiv</option><option>MiniLM</option></select></label>
<label>Minimum recall (%) <input required name="recall" type="number" min="0" max="100" step="0.01" value="0"></label>
<output aria-live="polite"></output>
</form>

| Corpus | Mode | Recall % | Winner | Reranks | Cold ms | Warm µs |
|---|---|---:|---|---:|---:|---:|
| arXiv | in_memory | 94.30 | PQ4 | 250 | 37.16 | 475 |
| arXiv | on_disk | 98.05 | BBQ | 34.54 | 8.40 | 508 |
| MiniLM | in_memory | 95.39 | PQ4 Quality | 50 | 1.92 | 37 |
| MiniLM | on_disk | 95.94 | ERQ2 | 14.84 | 1.22 | 56 |

The 128,000-row arXiv test used 768 dimensions and 128 held-out queries. MiniLM used 16,384 rows, 384 dimensions and 256 queries. Both used cosine, half precision and a single thread. Direct reads bypassed the guest page cache. Host and device caching could still affect timings.

Disk policy reduced scattered reads but increased total bytes and warm latency on both corpora. Use the [full reports](../benchmarks/vectors.md) before extrapolating to a different device or concurrency level.
