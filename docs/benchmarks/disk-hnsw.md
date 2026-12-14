# Disk HNSW: recall, latency and I/O under a memory budget

If a graph no longer fits in memory, each step may have to wait for a page.
This comparison gives `lucene-disk-hnsw`, stock Lucene's HNSW layout and
`lucene-ivf` the same total memory budget. Pinned data leaves different amounts available
for the simulated page cache. Use it to compare page misses.
For measured direct reads, see the [IVF cold trials](ivf.md#cold-rerank-reads).

Follow the [benchmark setup](../../benchmarks/disk-hnsw/README.md) to repeat
the simulation.

## Setup

- Machine: 4 vCPU Intel Xeon @ 2.1 GHz. Searches run one query at a time on
  one thread; GloVe 1000 and fastText 500 measured queries after as many
  warm-up queries. Recall@10 against exact ground truth.
- Every HNSW variant uses the same graph: Lucene's builder, M 16, beam 100,
  on full-precision vectors. Codes are 1-bit BBQ (`osq`, 4-bit query).
- The page cache has 4 KiB pages and CLOCK eviction, and holds the budget
  minus what the index keeps in memory regardless (`pinned`). A budget below
  the pinned size is not run. CPU time includes the simulated cache.
- A round trip is a read that misses, or one batch of ranges announced with
  `prefetch` before they are read. The latency estimates add 100 us
  (local NVMe) or 500 us (EBS-class block storage) per round trip to the
  CPU time. On blob storage behind a local cache, each round trip a RAM miss
  costs is an NVMe read; a cold NVMe miss costs a blob GET instead.

| index | pinned in memory | read through the cache |
|---|---|---|
| `disk` | per-node codes, upper levels | `.dhn` records (vector + neighbours), beam width W |
| `lean` (LM-DiskANN) | upper levels only | `.dhn` records that also hold the neighbours' codes |
| `stock-bbq` | `.vex` offsets | `.vex` adjacency, `.veq` codes, `.vec` vectors (rerank `ef`) |
| `stock-bbq-pinned` | `.vex` and `.veq` | `.vec` vectors only |
| `stock-f32` | `.vex` offsets | `.vex`, `.vec` (neighbours scored on floats) |
| `ivf` | `.ivm` (centroids) | `.ivp` clusters, `.ivv` rerank vectors (rerank 100) |

The stock model gives stock its best case: an expanded node's neighbour
codes are prefetched together (one round trip per hop rather than one per
neighbour), and the rerank vectors are prefetched together.

## GloVe-100 (390 000 x 100, cosine)

Files: `.dhn` 228 MB (7 records a page), `lean` 799 MB, stock `.vec` 156 MB,
`.veq` + `.vex` 30 MB. Fastest setting reaching recall@10 0.85, latency at
500 us a round trip:

| budget MiB | disk | lean | stock-bbq | stock-bbq-pinned | stock-f32 | ivf |
|---|---|---|---|---|---|---|
| 8 | does not fit (15 MB pinned) | 63.9 rt, 32.9 ms | 637 rt, 321 ms | does not fit (32 MB) | 182 rt, 92 ms | **2.0 rt, 1.1 ms** (0.850) |
| 16 | 63.9 rt, 33.0 ms | 63.9 rt, 32.9 ms | 542 rt, 273 ms | does not fit | 169 rt, 86 ms | **2.0 rt, 1.1 ms** |
| 32 | 63.0 rt, 32.6 ms | 63.6 rt, 32.7 ms | 183 rt, 94 ms | 2.0 rt, 2.6 ms | 164 rt, 83 ms | **2.0 rt, 1.1 ms** |
| 64 | 60.5 rt, 31.3 ms | 63.0 rt, 32.4 ms | 48 rt, 25.5 ms | 1.0 rt, 2.3 ms | 151 rt, 76 ms | **1.7 rt, 0.95 ms** |
| 128 | 48.4 rt, 25.3 ms | 61.3 rt, 31.7 ms | 1.2 rt, 2.4 ms | 1.0 rt, 2.0 ms | 110 rt, 56 ms | **1.0 rt, 0.71 ms** |
| in memory | 1.02 ms (0.879) | 0.91 ms (0.880) | 1.60 ms (0.873) | 1.49 ms (0.873) | 0.84 ms (0.874) | 0.13 ms (0.851) |

HNSW settings: disk and lean L 160, W 8 (recall 0.880); stock ef 320 (0.873),
stock-f32 ef 80 (0.874). With W 32 instead of 8, disk at 32 MiB takes 34.8
round trips (18.3 ms) for 0.884.

## fastText-300 (989 999 x 300, L2)

Files: `.dhn` 1352 MB (3 records a page), `lean` 4055 MB, stock `.vec` 1188 MB,
`.veq` + `.vex` 75 MB. This graph tops out near 0.82 recall@10 at ef/L 160
for every HNSW variant (the runs stopped at 160), so the floor is 0.8:

| budget MiB | disk | lean | stock-bbq | stock-bbq-pinned | ivf (0.874 at nprobe 32) |
|---|---|---|---|---|---|
| 32 | does not fit (61 MB pinned) | 11.2 rt, 6.3 ms | 302 rt, 152 ms | does not fit (79 MB) | **2.0 rt, 1.4 ms** |
| 64 | 11.4 rt, 6.7 ms | 11.0 rt, 6.2 ms | 234 rt, 118 ms | does not fit | **2.0 rt, 1.4 ms** |
| 128 | 10.6 rt, 6.2 ms | 10.6 rt, 5.9 ms | 26 rt, 14.1 ms | 1.0 rt, 1.8 ms | **2.0 rt, 1.4 ms** |
| 256 | 9.6 rt, 5.7 ms | 10.1 rt, 5.8 ms | 1.5 rt, 2.2 ms | 1.0 rt, 1.8 ms | **1.8 rt, 1.3 ms** |
| 512 | 0.9 rt, 1.2 ms | 1.4 rt, 1.4 ms | 1.0 rt, 2.0 ms | 1.0 rt, 1.9 ms | **1.0 rt, 0.89 ms** |
| in memory | 0.71 ms (0.824) | **0.67 ms** (0.824) | 1.54 ms (0.813) | 1.26 ms (0.813) | 0.38 ms |

HNSW settings: disk and lean L 160, W 32 (W 8 in memory); stock ef 160.

## Findings

- **Where the layout wins.** When the budget is below stock's graph plus
  codes (about 80 bytes a node in both sets), stock HNSW pages its
  adjacency and codes and pays at least a round trip per hop: 180-640
  round trips a query with BBQ, 110-180 with float vectors. The disk layout
  needs 11-64, so it is **3-24x faster than stock HNSW + BBQ** there at the
  same or better recall, and 2.5-2.8x faster than stock float HNSW (GloVe
  8-32 MiB, fastText 32-64 MiB). `lean` runs in any budget (2.6 MB and
  5.9 MB pinned: the upper levels) with the same round trips as `disk`.
- **Where it does not.** Once stock's graph and codes fit in memory,
  pinning them and streaming only the rerank vectors (`stock-bbq-pinned`)
  is one round trip a query, which no graph walk on disk can match: the
  disk layout's round trips are the search's sequential hops divided by the
  beam width. The page-cache store's plan to pin `.vex`/`.veq` and stream
  `.vec` is the right default for stock HNSW in that regime.
- **In memory** the layout is 1.5-2.3x faster than stock HNSW + BBQ at
  higher recall (stock float HNSW is faster still on GloVe, 0.84 ms, but
  keeps every float vector in memory): every expanded node is scored exactly from its record, so
  no separate rerank pass is needed and the walk follows exact scores.
  `lean` is the fastest, its neighbour codes sitting next to each other in
  the record instead of scattered over the resident code array.
- **Beam width** trades bytes for round trips: GloVe at 32 MiB took 61.9
  round trips at W 8, 42.8 at W 16 and 34.8 at W 32, reading 6-9% more
  records for the same recall. For blob storage W 32 is the better default;
  for local NVMe W 8.
- **IVF** announces every probed cluster with `prefetch_ranges` before the
  scan, and the rerank vectors before the rerank: 2 round trips a query at
  any budget (1 once the clusters stay cached), against nprobe round trips
  (45-111) when each cluster is read on its own. On GloVe at 16 MiB that is
  1.1 ms against 43 ms at 500 us a round trip, and on fastText at 32 MiB
  1.4 ms against 54 ms, ahead of every graph layout below the budget where
  stock's pinned files fit, and still ahead when they fit.
- **Page locality.** Breadth-first numbering puts 7 (GloVe) or 3 (fastText)
  records a page; at half the file cached (GloVe 128 MiB) 28% of expanded
  nodes still miss. A block-shuffling order (Starling, SIGMOD 2024) could
  raise hits per page.

## Memory as a share of the index, and blob-store requests

Budgets given as a share of each index's own bytes (`--budgets 50%,10%,2%`),
at recall@10 near 0.95 (GloVe; stock BBQ HNSW tops out at 0.93). Latency is
CPU plus 100 us a round trip; `gets` is runs of contiguous missed pages, the
ranged GETs a blob store would serve.

| GloVe index | RAM floor | 50% | 10% | 2% | GETs, KiB a query at 10% |
|---|---|---|---|---|---|
| ivf nprobe 128, rerank 300 (0.955) | 0.4% | 0.52 ms | 0.59 ms | 0.87 ms | 272, 1489 |
| disk L 480, W 32 (0.953) | 6.2% | 7.6 ms | 8.4 ms | does not fit | 936, 3744 |
| lean L 480, W 32 (0.953) | 0.3% | 7.3 ms | 8.3 ms | 8.4 ms | 897, 3587 |
| stock-bbq-pinned ef 640 (0.928) | 17% | 2.6 ms | does not fit | does not fit | - |
| stock-f32 ef 320 (0.953) | 1% | 53 ms | 80 ms | 98 ms | 4461, 19268 |

In memory IVF takes 0.37 ms and the HNSW variants about 2 ms here. IVF stays
within 0.25 ms of in memory down to 5% of its files; below a query's working
set (about 2 MB) the prefetched pages are evicted before they are read
(f16 rerank at 1.8 MiB: 122 round trips). Most of IVF's GETs are rerank
vectors, one page a candidate; the cluster scans are one GET a probe.
fastText-300 behaves the same way (IVF 0.88 ms at 2%, disk HNSW 5.1 ms at
5%).

## Wired in: `disk_hnsw` through the index path

The `extended` k-NN engine's `method: disk_hnsw` writes `DiskHnswVectorsFormat`
(`.dhm`/`.dhc`/`.dhn` beside stock HNSW's files) at flush and merge, and
`knn_top_hits` walks it. Measured through the real index path
(`crates/lucene-search/examples/knn_formats.rs --paged-mb N`: `IndexWriter`,
segment reader, the demand pager holding at most N MiB of the vector files
resident), against `hnsw` (stock graph on float vectors), one segment:
synthetic 200 000 x 128 (Gaussian blobs around 2 000 centres, L2), `m` 16,
`ef_construction` 100, BBQ codes, k 10, 300 queries after 200 warm-up ones,
4 vCPU sandbox. Files: `hnsw` 111 MB (`.vec` + `.vex`), `disk_hnsw` 255 MB (the
same, plus `.dhn` 117 MB of records and 3 MB of resident codes).
`faults` is page faults and refills per query. Latency includes this
sandbox's userfaultfd cost per fault (tens of microseconds), so read the
fault counts as the I/O measure; on NVMe each fault costs about the same
and on a blob cache more.

| budget | format | ef | recall@10 | mean us | p99 us | faults |
|---|---|---|---|---|---|---|
| 16 MiB | hnsw | 100 | 0.9997 | 17 452 | 32 185 | 589 |
| 16 MiB | disk_hnsw | 100 | 0.9967 | 4 126 | 13 218 | 80 |
| 32 MiB | hnsw | 100 | 0.9997 | 14 796 | 28 052 | 418 |
| 32 MiB | disk_hnsw | 100 | 0.9967 | 3 505 | 11 793 | 64 |
| 64 MiB | hnsw | 100 | 0.9997 | 6 811 | 14 549 | 148 |
| 64 MiB | disk_hnsw | 100 | 0.9967 | 2 076 | 7 262 | 38 |
| 128 MiB (fits) | hnsw | 100 | 0.9997 | 100 | 169 | 0 |
| 128 MiB (fits) | disk_hnsw | 100 | 0.9967 | 372 | 1 395 | 1.8 |
| in memory | hnsw | 100 | 0.9998 | 149 | 275 | 0 |
| in memory | disk_hnsw | 100 | 0.9952 | 208 | 653 | 0 |

(`paged.csv` and `in-memory.csv`, with `ef` 200, are in the project files under
`perf/disk-hnsw-wired/`. At `ef` 200 the order is the same: 18-49 ms against
10-22 ms at 16-64 MiB.)

- **When the index does not fit**, `disk_hnsw` takes 4-7x fewer page reads
  and runs 3.3-4.2x faster at 16-64 MiB of an index that needs 111 MB: each
  hop is one record read, where stock reads a neighbour list and then the
  vectors of its neighbours.
- **When it fits**, stock float HNSW is 2-4x faster (100 us against 372 us at
  128 MiB), and `disk_hnsw` costs 2.3x the disk. It is not a default: use
  `hnsw` while the vectors fit in memory, `disk_hnsw` when they do not.
- Recall is a little lower at the same `ef` (0.9967 against 0.9997): the
  walk ranks neighbours on 1-bit codes. `ef` 200 closes the gap at 4-5x
  the CPU of `ef` 100; the quantizer parameter (`erq4`, ...) trades the same
  way.
- A search with parents (nested k-NN), a deadline, patience or exploration
  slack, a filter passing at most `perLeafTopK` documents (or priced below a
  walk) and a walk that finds too few hits use the stock graph on the raw
  vectors, so their results do not change.

For a closer look at what the graph retrieves in each read, [follow a disk HNSW query](../../site/src/vectors/disk.md).
