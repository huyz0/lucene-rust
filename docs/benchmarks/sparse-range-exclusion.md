# Sparse probes and range exclusions

For dense counts, subtract each prohibited bitmap from the intersection of required operands. This leaves the scorer path intact for optional clauses with exclusions, pure negatives and scored queries. In a two-clause count a required range estimated at most maxDoc / 128 can instead supply candidates directly from its BKD tree. One point per indexed document permits unordered reads without sorting or deduplication. The other operand must declare equivalent numeric doc values through IndexOrDocValues and have a complete singleton column. Apply the live document mask and invert the probe result for exclusion. A prohibited clause cannot supply candidates.

## Results

The [large fixture](bkd-membership.md) used 1,048,576 documents. Exclusion keeps x >= a and prohibits y < a + 524,288. Sparse requires a <= x < a + 96 and y < a + 524,288. Reversing the required clauses should give identical hits. All requests need exact counts.

| Query | Stock Java req/s | Previous Rust req/s | New Rust req/s | Java p95 ms | New p95 ms |
|---|---:|---:|---:|---:|---:|
| Exclusion | 1,312 | 728 | 8,950 | 3.643 | 0.580 |
| Sparse | 7,698 | 9,094 | 11,628 | 0.679 | 0.455 |
| Reversed | 7,947 | 10,307 | 10,430 | 0.668 | 0.504 |

These warm development results on 8af8e878 used four HTTP clients, eight rounds per workload and a shared machine. Before the change, advancing scorers, single-document iteration and bulk scoring accounted for 77.7% of native exclusion samples. Afterward, subtree traversal accounted for 66.7% and subtraction for 1.6%.

A second run exchanged the libraries between servers. Taking the geometric mean of median paired throughput ratios from each placement, exclusion improved 9.92× and sparse improved 13.2% (10.6% reversed). CPU per request fell 92.8%, 19.1% and 15.6%, respectively. Dense and three-range AND were both 1.6% lower on balance. Results on other segment sizes, cold fields or different distributions can differ.
