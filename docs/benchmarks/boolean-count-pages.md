# Boolean count and numeric page benchmarks

For a dense set of required ranges, intersect one bitmap per operand. For optional clauses use union when one match suffices and intersection when every clause is required. For intermediate minimums, add each mask to a bit-sliced counter and compare it with the threshold once. Filter deleted documents before returning the count. A bitmap costs one bit per document of the leaf (128 KiB per million). Ordinary AND and OR use up to two bitmaps, while 1,024 threshold clauses can need eleven counter planes and a scratch bitmap, plus the operand plan. The plan runs while its bitmaps fit 16 MiB, so AND and OR count this way up to 64 million documents per leaf; Lucene allocates a leaf-sized bit set per dense range operand anyway. A lone prefix, wildcard, regexp or terms clause counts the same way: every expanded term's postings ORed into one bitmap and counted by popcount. Next to other operands, such a clause is one more bitmap in the plan when its terms cover more than 1/128 of the leaf; otherwise the sparse union leads the scorer. `IndexSearcher.count` takes this per-leaf path too, after the leaf's query cache.

The bounded numeric sort can fold its competitive slice into a required range on a proven single-valued long point field. Once hits are known, count the original query with the exact count path when the remaining threshold exceeds the number of documents in the leaf. Low thresholds retain early termination.

## Measurements

These are staged changes measured during development on lucene-rust 8af8e878 with OpenSearch 3.9.0 and Java 25. Four HTTP clients issued changing bounds over loopback, with one merged segment, no replicas and request and query caches disabled. The Rust nodes used the same experimental plugin and server for each comparison. The Java node used stock OpenSearch. The native code has no plugin or server dependency. Each row compares the stage introducing the listed optimization against its immediate baseline.

| Workload | Stock Java req/s | Before req/s | After req/s |
|---|---:|---:|---:|
| Two required ranges | 5,724 | 2,541 | 6,759 |
| Ascending top ten with two ranges | 4,394 | 2,294 | 7,974 |
| Two of three ranges | 2,431 | 1,546 | 7,167 |
| Four of eight ranges | 2,096 | 603 | 5,492 |

To reproduce the two-range fixture, index 131,072 rows with long fields x and y equal to the row number multiplied by 25,937 and 97,541 respectively, modulo 131,072. Use a = 307 times the request ordinal modulo 65,536. Filter on x >= a and y < a + 65,536. Request exact hit counts with size zero or sort ascending by x and fetch ten sources. The threshold fixture has 65,536 rows with eight independently generated uniform long values in [0, 65,536). Vary each upper bound around the midpoint and set minimum_should_match on the disjunction.

Compare counts, total-hit relations, sort keys and sources separately from timing. Include a deletion pass. Throughput depends on selectivity and hardware, and these warm numbers exclude indexing.
