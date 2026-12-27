# Paired review and handoff

Java 10.6.1 ↔ Rust daf328d9e plus captured changes. Read source, local dependency bytecode when needed, and history only. No builds, tests or product edits. Exclude OpenSearch plugin. Separate extensions and integration from port fidelity.

## Reviewer instructions

1. Claim a functional slice. Read Java and Rust callers, dependencies, invariants, data layout, lifecycle, dispatch, specialized and fallback paths before method comparison.
2. Inspect commits and diffs. Label documented reasons D, inference I and unknown U. Separate measurements with workload and revision from predictions.
3. Compare both directions. Map omissions and extras, semantics, errors, CPU, allocations, retained memory, concurrency, SIMD, scale and other query effects. Link method IDs and prior claims. Reuse sufficient evidence and reopen gaps.
4. Classify differences as equivalent, justified improvement, acceptable trade-off, regression, missing functionality or unresolved. After first pass a different reader must challenge each finding against both paths, counterexamples and history before promotion. Keep provisional observations separate.
5. Track revisit and independent verification separately. No area closure from counts, citations, commits or one confirmed claim. Resolve every path and gap with evidence and independently disposition findings first.

## Resume

Read checkpoint.md first. Reassess Index and Codecs together, Search, Store, then all remaining prior work. backlog.tsv partitions 31,632 scanned IDs at 0b7499ebd. Join to scan/files.tsv and scan/groups.tsv. Cohorts are queues, never a functional denominator. Map unscanned counterparts too. Keep IDs stable.
