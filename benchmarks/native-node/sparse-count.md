# Sparse exact counts across 16 segments

[Timing and RSS](sparse-count.csv) / [Native allocation probe](sparse-memory.csv) / [Dense comparison](boolean-range.md)

The same Java-written index served all runs in Linux sbx. The index has 1,048,576 documents in 16 unmerged segments of 65,536. Each call checked the exact count against Lucene. Both query caches were disabled. Java called IndexSearcher.count on a prepared query. Accelerated search used the generic NativeSearch.search entry point with a pre-encoded query, zero hits requested, exact totals and a per-call memory scope without an active breaker. Results cover warm search execution including the Java bridge. They exclude HTTP, JSON, task scheduling across nodes, security filtering and cold reads.

Term A matches IDs divisible by 997. X matches IDs divisible by 509 or 7,976. Price is a LongPoint permutation of the IDs obtained by multiplying by 7,919 modulo 1,048,576. AND, OR and A excluding X match 134, 3,110 and 918 documents. The two inclusive price ranges start at 532,310 and match 32 and 1,024 documents. A filtered by prices 0 through 4,095 matches six.

The previous implementation sought a rare term then fell back to scoring. Unmasked two-term counts now intersect posting cursors when either frequency is below one thirty-second of the segment. Exact term frequencies give the union or difference from the intersection. Dense pairs keep the window path. For a rare term and long range the counter probes the range bitmap only at the term's documents. This path caps the bitmap at 32 KiB per segment and returns it to the existing pool. Point walks reuse worker-local buffers for one-dimensional values up to eight bytes and leaves up to 1,024 points. Live-document masks still use the regular scorer.

Three trials rotated engine order. Each JVM used JDK 25, six active processors and a fixed 512 MiB heap, with the default vector module configuration. Each case used four warm-up batches followed by seven measured batches of 512 total counts divided across workers. The driver reports the median batch per process. At 64 workers each worker executes only eight operations per batch. Scheduling noise matters, and the figures do not establish p95 or p99 latency.

## Findings

Accelerated counts delivered 1.78x to 4.93x Java throughput across the 24 query and worker combinations. Combined allocation traffic was 94.3% to 99.2% lower than Java. The process peaks were also lower than Java at every worker count. Differences between native builds were small for peak RSS, particularly at one worker. Retained buffers and JVM startup make allocation savings a poor predictor of process peaks.

Against the previous native build, 23 of 24 median times improved. At 64 workers OR rose from 59.88 to 65.87 microseconds per count in the short batches, despite winning two paired rounds. A [longer OR run](sparse-or.csv) alternated the two native builds in four pairs of fresh processes using -Dsearch.case=or and -Dsearch.iterations=8192 at 64 workers. The optimized build won all four pairs, dropping median cost from 30.61 to 12.45 microseconds. This isolated run also changes JVM warmup and case order, so it cannot establish the cause of the short-batch regression.

## Count cost and allocation traffic

Times are microseconds of wall time per completed count. At multiple workers this measures inverse throughput. Speedup divides Java time by optimized time. Byte columns combine worker JVM allocations with native allocation traffic where applicable. Rounded values are medians across processes for time and JVM allocation, and means for the native probe.

| Workers | Query | Java us | Before us | After us | Speedup | Java B/op | Before B/op | After B/op |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | and | 135.72 | 122.84 | 56.73 | 2.39x | 330,625 | 478,725 | 4,885 |
| 1 | or | 200.38 | 143.43 | 51.63 | 3.88x | 497,132 | 480,782 | 4,006 |
| 1 | exclude | 175.84 | 200.35 | 50.47 | 3.48x | 321,352 | 761,206 | 4,470 |
| 1 | range32 | 161.79 | 104.46 | 89.90 | 1.80x | 96,040 | 55,796 | 5,476 |
| 1 | range1024 | 300.79 | 123.82 | 107.06 | 2.81x | 96,056 | 55,796 | 5,476 |
| 1 | term_range | 472.38 | 350.86 | 173.06 | 2.73x | 536,800 | 411,500 | 6,604 |
| 8 | and | 87.44 | 48.33 | 26.84 | 3.26x | 336,257 | 478,735 | 4,879 |
| 8 | or | 114.91 | 51.97 | 26.14 | 4.40x | 496,713 | 480,783 | 4,007 |
| 8 | exclude | 111.27 | 76.28 | 22.56 | 4.93x | 322,112 | 761,207 | 4,471 |
| 8 | range32 | 84.33 | 37.31 | 32.83 | 2.57x | 96,137 | 55,797 | 5,477 |
| 8 | range1024 | 98.61 | 43.69 | 38.37 | 2.57x | 96,081 | 55,797 | 5,477 |
| 8 | term_range | 220.69 | 113.72 | 61.61 | 3.58x | 537,705 | 411,501 | 6,605 |
| 32 | and | 109.08 | 62.43 | 45.04 | 2.42x | 336,567 | 478,892 | 5,136 |
| 32 | or | 131.47 | 66.57 | 37.76 | 3.48x | 498,136 | 481,533 | 4,036 |
| 32 | exclude | 135.66 | 74.42 | 34.66 | 3.91x | 321,466 | 762,417 | 4,698 |
| 32 | range32 | 89.53 | 50.21 | 44.79 | 2.00x | 96,115 | 55,799 | 5,479 |
| 32 | range1024 | 103.26 | 52.61 | 50.48 | 2.05x | 96,106 | 55,799 | 5,479 |
| 32 | term_range | 261.34 | 112.54 | 73.40 | 3.56x | 539,153 | 411,610 | 6,614 |
| 64 | and | 122.86 | 74.08 | 68.84 | 1.78x | 335,279 | 478,866 | 5,029 |
| 64 | or | 151.09 | 59.88 | 65.86 | 2.29x | 495,908 | 481,817 | 4,225 |
| 64 | exclude | 129.43 | 104.09 | 53.40 | 2.42x | 321,661 | 761,688 | 4,718 |
| 64 | range32 | 111.69 | 73.16 | 55.08 | 2.03x | 96,069 | 55,801 | 5,481 |
| 64 | range1024 | 122.12 | 82.44 | 38.60 | 3.16x | 96,085 | 55,801 | 5,481 |
| 64 | term_range | 221.68 | 140.18 | 97.05 | 2.28x | 538,508 | 411,792 | 6,691 |

## Peak process memory

Median Linux wait4 high-water RSS in MiB across three fresh JVMs per configuration. Each process ran the six cases in order. RSS includes startup, JVM heap and code, resident index pages, native library and worker buffers. Each group of six rows in the timing CSV repeats the same process peak.

| Workers | Java | Before | After |
|---:|---:|---:|---:|
| 1 | 448.0 | 161.9 | 161.3 |
| 8 | 459.3 | 167.3 | 165.0 |
| 32 | 465.7 | 186.5 | 183.2 |
| 64 | 481.8 | 208.7 | 203.6 |

## Allocation method and reproduction

ThreadMXBean covers allocating JVM workers. Native bytes come from a separate mimalloc build that counts successful allocation requests and the full new size of each reallocation. After 16 warmup counts each worker measured 64 counts. The peak increment in the memory CSV is the largest net increase in requested live native bytes within one sampled operation on one worker. It excludes previously retained scratch, stack, allocator overhead, other workers and resident pages. Only uninstrumented builds contribute timing and process RSS.

Use a disposable Linux sbx copy of the worktree. Build the previous and updated sources separately, using the same release flags. Save the production library before building the probe, which temporarily edits the FFI source and restores it on exit. The target library remains instrumented until rebuilt. Set CP to the plugin test runtime classpath including compiled SparseCountBench and SearchHotBench. Run from the repository root with a dedicated sparse-data directory.

```sh
# Use n=19 on the prior sources and n=20 on the updated sources.
cargo build --release --locked -p lucene-ffi --no-default-features --features crypto,mimalloc
cp target/release/liblucene_ffi.so "opt${n}.so"
python3 benchmarks/native-node/sparse_alloc_probe.py "alloc${n}.so"

# Place all four .so files in the current directory before starting trials.
export JAVA_OPTS="-Xms512m -Xmx512m -XX:ActiveProcessorCount=6 --enable-native-access=ALL-UNNAMED"
export CP
java $JAVA_OPTS -cp "$CP" org.lucenerust.opensearch.SparseCountBench build sparse-data 1
python3 benchmarks/native-node/sparse_trials.py
```

Production SHA-256 before `ec1cb3984a8b0876f575d182c42d4dbc6e6ae5e2b941d70d7b2aa63ef18892b4` and after `71fdf0232f58ed6424e1dbc7b439ade42308014141538eb3156265b93b0733d6`.
