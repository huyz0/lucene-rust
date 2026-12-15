# Secured exact counts in sbx

[Time, JVM allocation, route and RSS](secure-count.csv) / [Native allocation probe](secure-memory.csv) / [Unmasked baseline methodology](sparse-count.md)

All 42 comparisons favored the optimized build for throughput and allocation traffic. Throughput was 1.38x to 7.41x Java and 1.13x to 3.73x the previous native build. Combined requested bytes per operation fell by 97.8% to 99.3% versus Java. Peak RSS was lower than Java in all seven configurations. Relative to the prior native build it increased at 1% and 50% visibility with one worker and 10% visibility with eight workers. The strict improvement criterion remains unmet.

## What ran

The same 1,048,576 documents in 16 unmerged segments as the [sparse benchmark](sparse-count.md) gained three fields. The visibility integer equals document ID modulo 100. The role sees values below its percentage, excludes the secret keyword via FLS, and masks private_id, a keyword with sorted doc values. All three restrictions were active together. Each JVM checked every live bit against the generated role, checked that secret was absent and a sample doc value changed, and checked hidden and masked term counts. The timed queries target permitted fields. Count responses do not emit masked values and do not measure per-hit hashing.

The benchmark loaded the real OpenSearch 3.9.0 Security leaf and masking rules under a separate class loader. It selected the get action context to exercise reader-level DLS. Ordinary search can apply a query filter instead. Each JVM prepared one reader view and queries before timing. The hot path excludes role evaluation, reader acquisition, JSON and networking. Every timed count matched the Java oracle. Reader acquisition and query encoding selected native for 451,584 measured calls per native build, with no Java fallbacks. Native errors fail the run. This route count cannot distinguish a specialized kernel from the ordinary native scorer.

**Oracle caveat.** For this isolated get-action reader the full-domain IntPoint control returned 1,048,576 from Java IndexSearcher.count at 10% visibility. Its numDocs reports the physical count even though the live bits select 104,860. Native returned 104,860. The harness checks full-domain native counts directly against generated visibility and uses a narrower explicit visibility control for both engines. The discrepancy is outside the six timed cases and did not reproduce in the separate HTTP test below.

## Implementation

Two sparse term lists merge in document order, checking visibility once per candidate. Dense AND, OR and difference intersect their result words with live bits. Sparse term plus range probes both the range bitset and live mask. Single-valued long ranges use a point visitor that checks visible document IDs even for fully enclosed cells. A full-domain count can use mask cardinality when every document has a value. Repeated values use a deduplicating bitmap capped at 32 KiB, with larger multi-valued segments left to the regular scorer. Unmasked shortcuts are unchanged.

## Measurements

Three fresh JVMs per engine and configuration ran in rotating order in Linux sbx with JDK 25, six active processors, 512 MiB fixed heap and both query caches off. Each case used four warmups and seven measured batches of 512 operations. Times are medians of process medians in microseconds of wall time per completed operation, the inverse of throughput. They do not measure tail latency. At 64 workers there are eight operations per worker per batch.

Allocation traffic sums worker ThreadMXBean bytes and separate instrumented native allocation requests including the full new size for reallocations. The probe warmed up 16 times and sampled 64 calls per worker. Its peak increment is the highest net increase within a single worker call, excluding preexisting retained memory. RSS comes from Linux wait4 on uninstrumented JVMs, includes startup, preflight checks, the reader, resident pages and all six cases, and is repeated on six CSV rows per process.

## Throughput and allocations

| Visible | Workers | Query | Java us | Before us | After us | Speedup vs Java | Java B/op | Before B/op | After B/op |
|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 1% | 1 | and | 84.97 | 98.92 | 50.63 | 1.68x | 293,226 | 478,723 | 4,879 |
| 1% | 1 | or | 344.64 | 161.42 | 51.53 | 6.69x | 598,952 | 480,782 | 4,006 |
| 1% | 1 | exclude | 333.52 | 150.90 | 46.55 | 7.17x | 283,112 | 761,206 | 4,470 |
| 1% | 1 | range32 | 187.74 | 169.96 | 133.55 | 1.41x | 251,992 | 106,980 | 5,476 |
| 1% | 1 | range1024 | 391.63 | 285.29 | 242.99 | 1.61x | 367,320 | 191,272 | 5,476 |
| 1% | 1 | term_range | 286.45 | 304.72 | 164.32 | 1.74x | 424,544 | 411,500 | 6,604 |
| 10% | 1 | and | 91.03 | 95.07 | 49.61 | 1.83x | 293,072 | 478,723 | 4,879 |
| 10% | 1 | or | 348.77 | 156.18 | 52.49 | 6.64x | 598,968 | 480,782 | 4,006 |
| 10% | 1 | exclude | 343.13 | 158.81 | 47.10 | 7.28x | 283,064 | 761,206 | 4,470 |
| 10% | 1 | range32 | 188.21 | 166.65 | 136.60 | 1.38x | 251,992 | 106,980 | 5,476 |
| 10% | 1 | range1024 | 391.59 | 285.75 | 242.03 | 1.62x | 367,272 | 191,272 | 5,476 |
| 10% | 1 | term_range | 279.82 | 303.36 | 153.67 | 1.82x | 424,544 | 411,500 | 6,604 |
| 50% | 1 | and | 87.06 | 102.30 | 51.21 | 1.70x | 292,801 | 478,722 | 4,880 |
| 50% | 1 | or | 323.20 | 157.30 | 51.87 | 6.23x | 598,928 | 480,782 | 4,006 |
| 50% | 1 | exclude | 237.70 | 162.37 | 46.96 | 5.06x | 283,104 | 761,206 | 4,470 |
| 50% | 1 | range32 | 188.95 | 166.13 | 123.58 | 1.53x | 251,944 | 106,980 | 5,476 |
| 50% | 1 | range1024 | 390.63 | 291.45 | 236.19 | 1.65x | 367,288 | 191,272 | 5,476 |
| 50% | 1 | term_range | 286.17 | 303.48 | 153.75 | 1.86x | 423,904 | 411,500 | 6,604 |
| 90% | 1 | and | 94.23 | 111.24 | 50.67 | 1.86x | 292,712 | 478,731 | 4,880 |
| 90% | 1 | or | 280.62 | 159.13 | 51.11 | 5.49x | 598,856 | 480,782 | 4,006 |
| 90% | 1 | exclude | 162.61 | 176.31 | 47.33 | 3.44x | 283,080 | 761,206 | 4,470 |
| 90% | 1 | range32 | 187.73 | 172.99 | 129.63 | 1.45x | 251,950 | 106,980 | 5,476 |
| 90% | 1 | range1024 | 349.13 | 290.85 | 237.98 | 1.47x | 367,288 | 191,272 | 5,476 |
| 90% | 1 | term_range | 287.07 | 306.50 | 153.27 | 1.87x | 423,904 | 411,500 | 6,604 |
| 10% | 8 | and | 94.64 | 34.16 | 20.94 | 4.52x | 300,073 | 478,735 | 4,879 |
| 10% | 8 | or | 118.04 | 45.12 | 21.58 | 5.47x | 599,830 | 480,783 | 4,007 |
| 10% | 8 | exclude | 93.67 | 43.23 | 13.01 | 7.20x | 283,529 | 761,207 | 4,471 |
| 10% | 8 | range32 | 54.12 | 41.35 | 32.80 | 1.65x | 252,065 | 106,981 | 5,477 |
| 10% | 8 | range1024 | 93.54 | 70.52 | 57.34 | 1.63x | 367,321 | 191,273 | 5,477 |
| 10% | 8 | term_range | 86.49 | 76.80 | 39.62 | 2.18x | 424,161 | 411,501 | 6,605 |
| 10% | 32 | and | 70.34 | 42.58 | 23.96 | 2.94x | 300,586 | 478,882 | 4,945 |
| 10% | 32 | or | 128.42 | 45.83 | 20.83 | 6.17x | 599,104 | 480,905 | 4,562 |
| 10% | 32 | exclude | 93.95 | 46.59 | 13.99 | 6.71x | 283,014 | 761,741 | 4,477 |
| 10% | 32 | range32 | 54.05 | 38.45 | 34.07 | 1.59x | 251,994 | 106,983 | 5,479 |
| 10% | 32 | range1024 | 95.19 | 70.44 | 60.00 | 1.59x | 367,322 | 191,275 | 5,479 |
| 10% | 32 | term_range | 109.56 | 73.13 | 46.18 | 2.37x | 423,605 | 411,512 | 6,616 |
| 10% | 64 | and | 81.55 | 42.66 | 27.74 | 2.94x | 300,078 | 478,826 | 4,935 |
| 10% | 64 | or | 146.92 | 45.97 | 19.84 | 7.41x | 599,853 | 480,871 | 4,419 |
| 10% | 64 | exclude | 91.82 | 43.65 | 15.46 | 5.94x | 283,172 | 762,093 | 4,475 |
| 10% | 64 | range32 | 52.07 | 42.90 | 33.60 | 1.55x | 251,997 | 106,985 | 5,481 |
| 10% | 64 | range1024 | 95.73 | 71.01 | 59.46 | 1.61x | 367,325 | 191,277 | 5,481 |
| 10% | 64 | term_range | 123.08 | 80.20 | 39.21 | 3.14x | 424,021 | 411,535 | 6,621 |

## Whole-process peak RSS in MiB

| Visible | Workers | Java | Before | After |
|---:|---:|---:|---:|---:|
| 1% | 1 | 477.7 | 205.3 | 216.7 |
| 10% | 1 | 477.0 | 201.9 | 200.9 |
| 50% | 1 | 486.5 | 203.1 | 203.3 |
| 90% | 1 | 481.5 | 202.4 | 201.1 |
| 10% | 8 | 486.3 | 206.5 | 207.1 |
| 10% | 32 | 500.3 | 223.0 | 221.7 |
| 10% | 64 | 513.3 | 248.5 | 246.8 |

## Secured HTTP verification

The [node test](../../opensearch-plugin/e2e/secure_counts.py) ran the rebuilt worktree plugin and matching native library on a disposable Security-enabled OpenSearch 3.9.0 node in sbx. A single shard held 65,536 documents with refreshes every 4,096 documents. Four concurrent roles applied the same visibility thresholds, FLS exclusion and masked keyword policy. We checked returned sources and computed expected counts from the generated data. Request and index query caches were disabled.

[Node stats](secure-routes.json) recorded 140 accelerated executions for 140 single-shard searches and no new fallback reasons. The same seven shapes each ran 20 more times with index.search.accelerated disabled. All 140 Java controls passed without incrementing the acceleration counter. The additional full-domain visibility range returned the correct restricted total for every role on both paths. The isolated reader discrepancy did not reproduce on this endpoint. These tests establish correctness and routing for the sample, not HTTP latency, concurrent peak RSS, distributed execution, or which native kernel ran behind each search.

Run `python3 opensearch-plugin/e2e/secure_counts.py /absolute/path/to/fresh-disposable-home` with a fresh local distribution containing Security, custom codecs and the rebuilt accelerated plugin. It creates demo TLS settings and temporary users, binds loopback, writes secure-routes.json and stops the node. Discard that test home after use.


## Reproduction

Use a disposable Linux sbx checkout. Prepare the [release builds and allocation probes](sparse-count.md) numbered 20 for the previous build and 21 for the masked build. Compile the current SparseCountBench and SearchHotBench into the plugin test classpath. Keep the Security implementation jars outside CP for the dedicated loader. Put the 3.9.0 Security jars in plugins/opensearch-security.

```sh
export JAVA_OPTS="-Xms512m -Xmx512m -XX:ActiveProcessorCount=6 --enable-native-access=ALL-UNNAMED"
javac -proc:none -cp "$CP" -d secure-classes benchmarks/native-node/SecureCountBench.java
export CP="secure-classes:$CP"
for p in 1 10 50 90; do
  java $JAVA_OPTS -cp "$CP" org.lucenerust.opensearch.SecureCountBench build secure-data 1 "$p" plugins/opensearch-security
done
python3 benchmarks/native-node/secure_trials.py
```

Production SHA-256 before `71fdf0232f58ed6424e1dbc7b439ade42308014141538eb3156265b93b0733d6` and after `27ec79b94626d5af816e941c2f6a8b1f12fef5d961e8d605b849e0b92ad722ae`.
