# Deploy and verify

Start with the [installation requirements](../get-started.md#requirements) for OpenSearch 3.9.0. Use a matching build on each eligible Linux node and check for conflicting plugins before the first restart. Keep an inventory of mappings, index settings, templates, shard allocation and the build that can restore each index.

## Before traffic

1. Restore a representative snapshot in staging. Record the document counts, sample IDs, query results and model dependencies. Include deletes, filtered requests and cold reads.
2. Compare a standard-compatible index with the intended accelerated configuration. Inspect file formats and qualify a rollback reader before writing optional formats.
3. Size for refresh, concurrent queries, merge and recovery together. Use the [memory worksheet](memory.md) and measure the busiest shard.
4. Confirm the plugin is installed on every intended node. Check the service counters and verify writes, refresh, search, fetch and a replica recovery. [Rehearse failover](replication.md) and check that acknowledged writes survive promotion.
5. Roll out to a small traffic cohort. Compare p95, p99, rejection rate, native errors and search correctness against the recorded baseline. Pause expansion for unexplained mismatches, failed recoveries or sustained rejection increases.

The [operator reference](../reference/operations.md) contains the version-specific restart sequence. Follow [migration checks](migration.md) for an existing cluster and [stats interpretation](monitor.md) for steady state.
