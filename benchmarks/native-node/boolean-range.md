# Boolean and range counts in sbx

The optimized build had lower median wall time per operation than the previous build and Java for all 24 combinations. It beat Java in 90 of 96 paired observations. Narrow range at 64 workers was the least consistent, winning two of four. This is a microbenchmark on dense data. It does not qualify the plugin for release.

## Measurement

[Final observations](boolean-range-final.csv) compare the previous generic-count library (opt17, SHA-256 prefix f321ccd368c3) and the retained build (opt19, ec1cb3984a8b). All measurements use the same Java harness, index and distribution classpath. The Linux sbx has 6 CPUs and 12 GiB of memory. Rust 1.97.1 release builds use crypto and mimalloc. JDK 25 ran with six active processors and a 512 MiB fixed heap. The Java vector incubator module was inactive. JVM worker counts above six oversubscribe the CPUs.

Each build ran in four fresh JVMs with order alternating by pair. In each process each case had four warmup and seven timed rounds of 1,024 operations distributed across the workers. Cells show the median of the four process medians in microseconds per operation. Lower is better. These timings measure inverse aggregate throughput, not individual request latency. The Java column uses the same JVM as the candidate. The raw file includes the controls for both builds.

Java runs Lucene IndexSearcher.count. Native runs NativeSearch.search with a pre-encoded query, zero hits, an exact total and a new request scope per operation. There is no active breaker or network. Both query-result caches are off. An exploratory run with mismatched caches was discarded. The harness checks every native total and relation against Lucene. JVM bytes per operation come from worker thread allocation counters. They exclude native allocations and peak resident memory.

| Workers | Query | Previous µs | Optimized µs | Java µs | Reduction vs Java | Wins vs Java | JVM B/op native | JVM B/op Java |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | and | 45.85 | 20.22 | 46.18 | 56.2% | 4/4 | 456 | 27379 |
| 1 | or | 46.37 | 18.38 | 28.84 | 36.3% | 4/4 | 376 | 36936 |
| 1 | exclude | 117.55 | 18.65 | 561.77 | 96.7% | 4/4 | 376 | 26368 |
| 1 | range_narrow | 11.25 | 6.69 | 14.57 | 54.1% | 4/4 | 376 | 6424 |
| 1 | range_wide | 17.52 | 7.72 | 20.84 | 62.9% | 4/4 | 376 | 6440 |
| 1 | term_range | 160.23 | 39.43 | 60.19 | 34.5% | 4/4 | 376 | 36421 |
| 8 | and | 13.03 | 5.98 | 6.79 | 11.9% | 3/4 | 376 | 26772 |
| 8 | or | 12.20 | 5.97 | 9.11 | 34.4% | 4/4 | 376 | 36525 |
| 8 | exclude | 28.78 | 5.33 | 114.27 | 95.3% | 4/4 | 376 | 26276 |
| 8 | range_narrow | 3.54 | 2.35 | 3.54 | 33.6% | 4/4 | 376 | 6352 |
| 8 | range_wide | 4.93 | 2.35 | 4.94 | 52.4% | 4/4 | 376 | 6368 |
| 8 | term_range | 38.79 | 11.00 | 14.28 | 23.0% | 4/4 | 376 | 36016 |
| 32 | and | 12.33 | 5.71 | 6.92 | 17.5% | 3/4 | 377 | 26756 |
| 32 | or | 12.43 | 6.13 | 7.43 | 17.6% | 3/4 | 377 | 36448 |
| 32 | exclude | 29.34 | 5.87 | 113.63 | 94.8% | 4/4 | 377 | 26276 |
| 32 | range_narrow | 4.15 | 3.09 | 3.44 | 10.1% | 4/4 | 377 | 6352 |
| 32 | range_wide | 5.94 | 3.35 | 5.91 | 43.2% | 4/4 | 377 | 6368 |
| 32 | term_range | 42.86 | 12.76 | 16.52 | 22.7% | 4/4 | 377 | 36016 |
| 64 | and | 13.71 | 7.32 | 8.11 | 9.8% | 4/4 | 379 | 26756 |
| 64 | or | 14.90 | 7.08 | 8.03 | 11.8% | 3/4 | 379 | 36448 |
| 64 | exclude | 29.02 | 7.92 | 123.34 | 93.6% | 4/4 | 379 | 26276 |
| 64 | range_narrow | 5.05 | 4.28 | 4.85 | 11.7% | 2/4 | 379 | 6352 |
| 64 | range_wide | 6.38 | 3.92 | 6.42 | 39.0% | 4/4 | 379 | 6368 |
| 64 | term_range | 42.51 | 12.60 | 17.07 | 26.2% | 4/4 | 379 | 36016 |

## Workload and changes

The Java-written segment contains 16,384 documents. A matches even IDs and X matches IDs divisible by three. AND requires A and filters on X. OR accepts either. Exclude requires A and prohibits X. Price is a permutation of 0 through 16,383 stored as one LongPoint per document. The inclusive ranges cover 3,250 through 3,281 and 2,077 through 10,318. The mixed query requires A and filters on the wide range.

The [first optimization](boolean-range.csv) combines dense two-clause postings in 4,096-document windows after a query cache miss. It uses population counts on the resulting words and checks cancellation between windows. A term must occur in at least one thirty-second of the segment and the segment must have at least 1,024 documents. Mixed term and long-range intersections reuse the range bitset on segments up to 262,144 documents, bounding the temporary set to 32 KiB. Masked segments use the regular scorer. The point counter handles repeated values in bulk and compares shared prefixes once for one-dimensional runs with single-byte suffixes.

The first implementation still trailed Java for AND at eight and 32 workers. The final version borrows the second postings cursor in place, sums population counts per window, skips preparing query cache keys when disabled and shares the dense range builder. Sparse range fallbacks avoid a redundant leaf traversal. The two optimization series were run separately, so compare each to its own paired baseline.

The differential test covers two segments, partial windows, deletes, signed ranges, repeated points, missing and rare terms, minimum-should-match and threshold equality. The Rust tests compare the dense path to the normal scorer over Java-written postings. Other query shapes, larger indexes, cold storage, enabled caches, end-to-end tail latency and peak memory need separate measurements.

## Reproduce

Run `gradle -p opensearch-plugin booleanRangeBench` with the plugin prerequisites installed. Use `-PrangeIndex=/absolute/path/to/dedicated-index` to reuse the same bytes across runs. The recorded pairs invoked the compiled harness directly with each library selected through `-Daccelerated.library.path`. Keep the native cache budget change in the separate benchmark JVM.
