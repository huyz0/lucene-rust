# Faiss codec indexes vs our IVF and HNSW

A matching index name does not tell you whether two implementations make the same speed and recall tradeoff. Compare recall first and keep build times separate from query latency because the builders below use different thread counts.

glove-wiki-gigaword-100 (390 000 vectors, 100 dims, cosine as inner product on
normalised vectors), 1 000 queries, recall@10 against exact search, one query
per call on one thread. Container: 4 cores, 15 GB. Files from
`benchmarks/ivf/prepare.py`.

- `native-faiss-*`: `lucene-faiss` (this repo, `examples/faiss_bench.rs`),
  `IDMap,HNSW16` (efConstruction 100) and `IDMap,IVF1015,Flat`. Single-thread build.
- `faiss-*`: python faiss 1.16 (`faiss_hnsw_bench.py`, `faiss_bench.py`), built with all cores.
- `ivf-*` / `hnsw-bbq`: our `lucene-ivf` (`ivf_bench`), quantized with full-precision rerank.

| index | setting | recall@10 | latency µs | pinned MB |
|---|---|---|---|---|
| native-faiss-hnsw | ef 64 | 0.882 | 238 | 215 |
| native-faiss-hnsw | ef 128 | 0.935 | 445 | 215 |
| native-faiss-hnsw | ef 256 | 0.966 | 920 | 215 |
| faiss-hnsw (python) | ef 64 | 0.857 | 156 | 212 |
| faiss-hnsw (python) | ef 128 | 0.909 | 411 | 212 |
| faiss-hnsw (python) | ef 256 | 0.947 | 684 | 212 |
| native-faiss-ivf | nprobe 32 | 0.942 | 787 | 163 |
| native-faiss-ivf | nprobe 64 | 0.975 | 1111 | 163 |
| faiss-flat (python) | nprobe 32 | 0.939 | 524 | 160 |
| faiss-flat (python) | nprobe 64 | 0.975 | 993 | 160 |
| our ivf-sq7 +rerank 50 | nprobe 64 | 0.956 | 304 | 43 (+156 vectors read) |
| our ivf-osq4 +rerank 50 | nprobe 64 | 0.956 | 295 | 33 (+156 vectors read) |
| our ivf-osq4 +rerank 50 | nprobe 128 | 0.983 | 529 | 33 |
| our hnsw-bbq | ef 320 | 0.796 | 580 | 45 |

Build (390k vectors): native HNSW 156 s single-thread vs 39 s python on four
threads; native IVF-flat 22.5 s vs 7.5 s.

Reading: the native port matches Faiss's recall at the same settings (graphs
differ slightly because the build order is not threaded) and is 1.0-1.5x its
latency per query; index files are within 1.5% of Faiss's. Against our own
engines the Faiss-format indexes cost 4-5x the pinned memory and 2-3x the
latency at equal recall, because they scan full-precision vectors. Faiss
is the engine a mapping gets when it names none, as in stock, so existing
mappings behave the same; it does not replace IVF/HNSW, which are opt-in
through the `extended` engine.

## After optimisation (2026-11-18)

Same data and harness; the container is shared and noisy, so each latency is the
median of three runs (best run in brackets) and python Faiss was re-run in the same
window. What changed: the example and plugin allocator is mimalloc (the HNSW build
was glibc-malloc bound: 2 min of system time), one visited set per build worker and
a thread-local epoch set per search thread (a 390 KB memset per query before),
neighbour vectors prefetched before their distances are computed, fused multiply-add
distances, IVF lists scanned without touching the heap for non-qualifying vectors,
and k-means assignment four vectors per centroid load. Results are unchanged
(same ranked ids as Faiss in the fixture tests; recall matches before/after).

| index | setting | recall@10 | latency µs (median, best) | before |
|---|---|---|---|---|
| native HNSW | ef 64 | 0.876 | 148 (123) | 238 |
| native HNSW | ef 128 | 0.933 | 354 (268) | 445 |
| native HNSW | ef 256 | 0.965 | 624 (508) | 920 |
| python Faiss HNSW | ef 128 | 0.909 | 288 | 411 |
| python Faiss HNSW | ef 256 | 0.947 | 495 | 684 |
| native IVF-flat | nprobe 32 | 0.942 | 711 (663) | 787 |
| native IVF-flat | nprobe 64 | 0.975 | 1337 (1266) | 1111 |
| python Faiss IVF-flat | nprobe 64 | 0.975 | 1102 | 993 |

Build: HNSW 156 s → 34.5 s (python Faiss 39 s, four threads). IVF-flat 22.5 s → 26 s,
unchanged within noise: it is 25 k-means iterations of brute-force assignment
(about 660 GFLOP), where Faiss's BLAS is ahead (7.5 s). A 4x2 register tile was tried
and was 3x slower (spills), so it was dropped. IVF search at nprobe 64 is memory
bound (10 MB of lists per query) and sits within about 15% of Faiss.

## GEMM assignment and shared SIMD kernels (2026-11-18)

k-means training and the final list assignment of `IDMap,IVF<n>,Flat` now rank
centroids with one matrix product per 256-vector block (`lucene_util::gemm::dot_rows`,
the `matrixmultiply` micro-kernels, no C BLAS) as Faiss does with BLAS: Euclidean
ranks `c.c/2 - x.c`, inner product `-x.c`. Distances in searches and scans use the
shared AVX2 (x86) and NEON (aarch64) kernels of `lucene_util::simd`. Same data,
three-run medians:

| index | setting | recall@10 | latency µs | python Faiss µs |
|---|---|---|---|---|
| native HNSW | ef 64 | 0.880 | 121 | 204 |
| native HNSW | ef 128 | 0.933 | 233 | 288 |
| native HNSW | ef 256 | 0.964 | 502 | 495 |
| native IVF-flat | nprobe 32 | 0.942 | 489 | 546 |
| native IVF-flat | nprobe 64 | 0.974 | 990 | 1102 |

IVF-flat build 26 s → 9.5 s (python Faiss 7.5 s, BLAS), same recall. Our own IVF
(`lucene-ivf`) already clusters with a hand-tiled SIMD kernel; swapping its
`full_assign` for the same GEMM was measured (390k x 100, 1693 clusters, 10 full
rounds): 13.8 s vs 13.1 s with identical recall, about 5% on a non-default setting,
so it was not adopted.

## SQ8 storage (2026-11-18)

`IDMap,SQ8`, `IDMap,IVF<n>,SQ8` (residual codes, as Faiss builds them) and
`IDMap,HNSW<M>,SQ8` are read, written, searched and built: one byte per component
between a per-dimension minimum and range (`QT_8bit`). The six fixtures made by
real Faiss 1.16 (L2 and inner product) read and write back byte for byte, and
searches return Faiss's ranked ids and distances, plain and filtered; indexes built
here open and search in real Faiss (`scripts/verify-faiss-read.py`). Other
quantizers (`SQ4`, `SQfp16`) are refused by name. Decoding follows Faiss's
vector kernels (multiply by 1/255, fused multiply-add), and a code is scored
directly, without decoding to a temporary vector.

glove100, 390k x 100, one thread, three-run medians; python Faiss 1.16 in the same window:

| index | setting | recall@10 | latency µs | python Faiss | size MB |
|---|---|---|---|---|---|
| native IVF-flat | nprobe 64 | 0.974 | 990 | 1102 | 163 |
| native IVF-SQ8 | nprobe 16 | 0.871 | 389 | 1021 | 45.7 |
| native IVF-SQ8 | nprobe 32 | 0.924 | 837 | 2193 | 45.7 |
| native IVF-SQ8 | nprobe 64 | 0.953 | 1388 | 4245 | 45.7 (Faiss 42.5) |
| native HNSW-flat | ef 128 | 0.933 | 233 | 288 | 215 |
| native HNSW-SQ8 | ef 64 | 0.866 | 146 | 388 (recall 0.844) | 98.4 |
| native HNSW-SQ8 | ef 128 | 0.916 | 272 | 636 (0.893) | 98.4 (Faiss 95.3) |
| native HNSW-SQ8 | ef 256 | 0.943 | 546 | 1091 (0.928) | 98.4 |

Build: IVF-SQ8 8.9 s (python Faiss 9.3 s), HNSW-SQ8 57.8 s (python 57.0 s). Against flat
storage SQ8 is 3.6x (IVF) and 2.2x (HNSW) smaller at 0.02 lower recall; IVF-SQ8 costs
1.4x the flat scan time (decoding), HNSW-SQ8 about 1.2x. Serialization itself was not
the cost: 1.0-1.7 GB/s, 0.1-0.2 s for a 160 MB index.

## As the plugin's `faiss` engine (2026-11-30)

The engine is the `faiss` k-NN engine of the OpenSearch plugin (compatible
implementation, no Faiss library): each segment gets its Faiss index beside the raw
vectors, through the same writer, merge and `knn_top_hits` path as the other formats.
glove100 (390k x 100, cosine), one segment, 500 queries, one thread, 4 vCPU sandbox,
`knn_formats` (`--formats hnsw,faiss-hnsw` and `--formats faiss-ivf-512`; the two ran
at the same time, so the latencies carry some noise):

| format | setting | recall@10 | mean µs | p99 µs |
|---|---|---|---|---|
| `lucene` engine `hnsw` (m 16, ef_construction 100) | ef 32 | 0.800 | 121 | 236 |
| | ef 64 | 0.865 | 160 | 279 |
| | ef 128 | 0.910 | 346 | 598 |
| | ef 256 | 0.943 | 521 | 776 |
| `faiss` `hnsw` (m 16, ef_construction 100) | ef 32 | 0.829 | 108 | 194 |
| | ef 64 | 0.886 | 228 | 361 |
| | ef 128 | 0.929 | 406 | 731 |
| | ef 256 | 0.964 | 720 | 946 |
| `faiss` `ivf` (nlist 512) | nprobes 1 | 0.502 | 52 | 135 |
| | nprobes 4 | 0.753 | 189 | 371 |
| | nprobes 16 | 0.920 | 871 | 1570 |
| | nprobes 64 | 0.986 | 2453 | 3432 |

Build and size (one segment): `lucene` `hnsw` 134.6 s, 180.5 MB; `faiss` `hnsw` 222.0 s
(single-threaded build), 381.1 MB (the raw vectors plus the index, which holds the vectors
again); `faiss` `ivf` 5.8 s, 327.0 MB. At equal `ef` the Faiss graph reaches 0.02 to 0.03 higher recall at 0.9 to 1.4x
the latency of Lucene's, so it is not a faster path; use it for compatibility with stock's `faiss` engine. The
default `nprobes` of 1 (Faiss's, and stock's) gives 0.50 recall at `nlist` 512; set `nprobes` in the
query or a larger `nlist` ratio.

## Limit of `nlist`

Stock caps `nlist` at 20000, and so does this engine. Training takes 25 iterations over a sample of up to 256
points a centroid, so its cost grows with the sample size times `nlist`, and the centroids (`nlist` times the
dimension, 4 bytes each, plus a double-precision sum while training) are held in memory for every segment and
scanned for every query. Synthetic clustered data, 60000 vectors of 64 dimensions, 4 cores, one segment:

| `nlist` | Build | Peak RSS | Latency at nprobes 4 | Recall@10 at nprobes 1, 4, 16 |
| --- | --- | --- | --- | --- |
| 1000 | 2.9 s | 82 MB | 21 us | 0.996, 1.000, 1.000 |
| 4000 | 12.5 s | 109 MB | 37 us | 0.766, 0.998, 1.000 |
| 16000 | 53.4 s | 178 MB | 212 us | 0.088, 0.841, 1.000 |

Build time grows linearly with `nlist`, the centroid scan makes every query slower, and a larger `nlist` needs a
larger `nprobes` for the same recall. At 65536 lists and 768 dimensions the centroids alone are 200 MB a segment
(61 MB at 20000), and a merge trains them again.

Before migrating an existing index, [check the supported Faiss file layouts](../../site/src/guides/vector-search.md#the-faiss-engine).

## Product code search

How much work can a query reuse across candidates? For [Faiss PQ](../../site/src/vectors/faiss-pq.md), a table holds the distance from each query group to every representative pattern. HNSW can reuse that table across the walk. In residual IVF with L2 distance the query changes with each list centre. Computing all 256 distances per group can cost more than directly scoring a short list, so the scanner uses a table only when the list has at least as many entries as there are patterns per group.

This local microbenchmark compares two versions of the native code scorer on the same Faiss 1.16 indexes. Each row shows median time per query across three runs after a warm-up, rounded to the nearest microsecond. The input was 12,000 synthetic 64-dimensional vectors, 128 queries, one query at a time, top 10, L2, on x86-64 in the capped Linux test container. The times exclude indexing, OpenSearch and final scoring on the original vectors.

| Index and depth | Direct scoring baseline | Optimised scorer |
|---|---:|---:|
| HNSW16, 8 groups × 8 bits, efSearch 64 | 67 µs | 33 µs |
| IVF64, 8 groups × 8 bits, 8 probes | 47 µs | 42 µs |
| IVF64, 8 groups × 4 bits, 8 probes | 47 µs | 12 µs |

For eight-bit IVF, the short-list path specialises the distance calculation for groups of eight coordinates. The top-hit ID checksum stayed the same for each pair. Compare recall on your own embeddings before choosing between rows. The 4-bit and 8-bit indexes can return different neighbours.

To repeat the optimised run, create the files with Python and `faiss-cpu==1.16.0` in the repository root.

```python
import faiss
import numpy as np

faiss.omp_set_num_threads(1)
x = np.random.default_rng(5).standard_normal((12000, 64)).astype("float32")
for factory in ["HNSW16,PQ8", "IVF64,PQ8x8", "IVF64,PQ8x4"]:
    index = faiss.index_factory(64, factory)
    index.train(x)
    index.add(x)
    faiss.write_index(index, factory.replace(",", "_") + ".idx")
```

```sh
scripts/docker-test.sh cargo run --release -p lucene-faiss --example pq_bench -- \
  HNSW16_PQ8.idx IVF64_PQ8x8.idx IVF64_PQ8x4.idx
```

## Filtered searches (2026-12-31)

GloVe-100, first 500k vectors (normalised, l2), one segment, `HNSW16` (efConstruction 100) and `IVF1024,Flat`, one core, k 10, 100 candidates. Unfiltered, the same Faiss files searched by Faiss 1.16 (C++, AVX-512) and by ours match: IVF nprobe 8/32/128 211/744/2,580 µs vs 254/741/2,614 µs, HNSW ef 64/100/256 191/279/759 µs vs 216/322/759 µs, equal recall. Filtered searches had three gaps, each fixed:

| Case | Before | After | Reference |
|---|---:|---:|---|
| HNSW, range filter 0.1% (exact scan) | 437 µs | 96 µs | lucene field 81 µs |
| HNSW, range filter 1% (exact scan) | 661 µs | 311 µs | lucene field 270 µs |
| HNSW, range filter 5% | 4.1 ms, recall 0.93 (walk) | 1.9 ms, recall 1.0 (scan) | lucene field 1.3 ms, 1.0 |
| HNSW, range filter 10% | 4.3 ms, recall 0.93 (walk) | 2.4 ms, recall 1.0 (scan) | lucene field 2.1 ms, 0.92 |
| IVF nprobe 32, 5% filter | 866 µs | 397 µs | Faiss C++ 294 µs |

- The exact scan went through Java's graphless exhaustive branch, which tests every ordinal of the segment; it now steps through the accepted ordinals (same ordinals, same order).
- A filtered walk costs about 4.6 µs per `efSearch` slot at every filter from 5% to 50% (the beam grows as the filter narrows, up to 8x), the scan about 38 ns per passing vector, so they cross near a 15% filter. `FAISS_WALK_SLOT_COST` 8 scans when `ln(size) * efSearch * 8` exceeds the passing count. At 4 the 10% filter would walk (3.5 ms against a 1.9 ms scan), at 16 a 20% filter would scan (3.8 ms against a 2.4 ms walk).
- The IVF scan computed every distance before the filter test; like Faiss (`use_sel`) it now tests the filter first, and only when the caller filters, so unfiltered searches are unchanged (interleaved medians 235/235 µs at nprobe 8, 844/810 µs at 32).
- Our IVF training (`kmeans::train`) leaves lists as balanced as Faiss's on this data: imbalance 1.44 vs 1.42, the same vectors scanned per probe.

Tools (Faiss-file bench, filtered engine bench, HTTP driver) and raw results are kept outside the repository with the run.
