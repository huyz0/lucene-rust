# Memory and garbage collection

A smaller JVM heap can leave more room for file pages, but native allocations also count against the node budget. Read pause times alongside tail latency; resident size also includes native allocations and mapped file pages, and counters that report the same page can overlap, so do not add them. Memory limits and settings: [Operating it](../reference/operations.md#memory).

| Report | What it measures |
|---|---|
| [Garbage collection](../reference/benchmarks/gc-pressure.md) | heap allocation, GC pauses and tail latency against stock at a 1 GB and a 4 GB heap |
