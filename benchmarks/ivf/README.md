# IVF benchmarks

Recall and single-thread latency of `lucene-ivf` against Lucene's HNSW + BBQ
(this port's `Lucene104HnswScalarQuantizedVectorsFormat` with 1-bit codes)
and against Faiss, on public word-vector sets the container can download.

## Data

[gensim-data](https://github.com/RaRe-Technologies/gensim-data) releases,
which are GitHub release assets:

| set | vectors | dim | metric |
|---|---|---|---|
| `glove-wiki-gigaword-100` | 390 000 base + 10 000 queries | 100 | cosine |
| `fasttext-wiki-news-subwords-300` | 989 999 base + 10 000 queries | 300 | L2 |

```
curl -LO https://github.com/RaRe-Technologies/gensim-data/releases/download/glove-wiki-gigaword-100/glove-wiki-gigaword-100.gz
python3 prepare.py glove-wiki-gigaword-100.gz /tmp/data/glove100 cosine
```

`prepare.py` drops zero and duplicate rows, holds out 10 000 random vectors
as queries and computes the exact 100 nearest neighbours with
`faiss.IndexFlat` (`pip install faiss-cpu numpy`).

## Runs

```
cargo run --release -p lucene-ivf --example ivf_bench -- /tmp/data/glove100 cosine --hnsw
python3 faiss_bench.py /tmp/data/glove100 cosine --nlist <clusters ivf_bench reported>
```

Both print `index,config,build_s,recall@10,latency_us,qps,pinned_mb,vectors_mb`.
Builds use every core; searches run one query at a time on one thread.
`pinned_mb` is what has to stay in memory or on local NVMe for a search to
avoid remote reads (IVF: meta and postings; HNSW: 1-bit codes and level-0
adjacency; Faiss: the serialized index without its refine store);
`vectors_mb` is the full-precision vectors, read only for reranking.
`ivf_bench` adds `avg_reranked`, the full-precision vectors a query read
(with `--rerank auto` or `bN`, fewer than the cap once the error bounds
stop the rerank early); `--nprobe auto` probes the field's calibrated share
of its clusters.

Results: [`docs/benchmarks/ivf.md`](../../docs/benchmarks/ivf.md).

## Four-bit product quantization

Use the same prefix and ground truth for each profile. For cosine data run

```sh
scripts/docker-test.sh cargo run --release -p lucene-ivf --example ivf_bench -- PREFIX cosine \
  --queries 256 --quantizers bbq,pq4,pq4_compact,pq4_quality \
  --rerank-encoding f16 --nprobe auto,16 --rerank auto,128
```

One local run on 16,384 vectors of dimension 384 with 65 lists, 16 probes
and 128 reranked candidates gave the following results for 256 queries.

| Quantizer | Dimensions per group | Recall@10 | Mean µs | Pinned MB |
|---|---:|---:|---:|---:|
| bbq | — | 0.9688 | 47 | 1.3 |
| pq4_quality | 4 | 0.9680 | 51 | 1.0 |
| pq4 | 6 | 0.9629 | 47 | 0.7 |
| pq4_compact | 8 | 0.9445 | 44 | 0.6 |

All rows also used 12.7 MB for reranking. The smaller codes chiefly saved
pinned memory. With automatic reranking BBQ averaged 37 candidates and
29 µs versus 60 candidates and 34 µs for pq4. This small in-memory run
does not measure cold storage, graph traversal or concurrent tail latency.
The PQ4 profiles share a global codebook per field in each segment. Each
group uses four bits, with zero padding for an odd final group. Posting
blocks round up to 32 rows.

## Automatic selection

To compare with the former five candidates, use the command above with
`--quantizers auto_legacy,auto --nprobe auto --rerank auto,128`.
`auto_legacy` is a benchmark-only name. The runner reports the chosen
quantizer family and bytes per code on stderr.

Local cosine runs with 256 queries and f16 reranking yielded the following
results at automatic depth. The legacy comparison used 64 calibration
queries. The expanded comparison used 128 for the same eight candidates
on each segment.

| Vectors × dimensions | Mode | Choice | Recall@10 | Mean µs | Pinned MB | Mean reranked | Build s |
|---|---|---|---:|---:|---:|---:|---:|
| 16,384 × 384 | legacy | BBQ | 0.9574 | 29 | 1.3 | 37.1 | 0.4 |
| 16,384 × 384 | auto | PQ4 Quality | 0.9539 | 36 | 1.0 | 50 | 0.7 |
| 128,000 × 768 | legacy | BBQ | 0.9691 | 269 | 17.4 | 33.6 | 6.8 |
| 128,000 × 768 | auto | PQ4 Balanced | 0.9492 | 250 | 10.9 | 250 | 8.8 |

At 64 calibration queries, the expanded set selected PQ4 Quality on the
smaller dataset with only 30 reranks and recall@10 of 0.9195. Using 128
raised recall to 0.9539. Using 256 gave the same recall with twice as many
probes. Calibration is an estimate. On the larger dataset, forcing 128
reranks lowered PQ4 recall to 0.9164. The in-memory timings exclude cold
I/O. A larger rerank count can be expensive on disk even when the codes
save pinned memory.
