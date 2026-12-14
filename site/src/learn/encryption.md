# Operate encrypted shards

Choose the encryption and key-provider configuration before indexing. Verify that every node eligible for relocation can read the same encrypted files. Keep the exact configuration and key lifecycle with your recovery procedure. See the [encrypted store reference](../reference/pluggable-storage.md#in-opensearch-the-encrypted-store-type) for provider-specific settings.

## Rehearse recovery

1. Write and commit a small test shard. Read stored fields and run a query after reopening it so the test covers existing files.
2. Relocate a replica to a second authorised test node. Verify counts and representative results. Budget for copying encrypted files again because stale local encrypted replicas cannot reuse the ordinary footer comparison.
3. Restore an older snapshot into an isolated compatible environment with the required historical keys. Verify reads after caches have expired. Record the restore time and key-service dependencies.

File names and sizes remain visible and OpenSearch commit metadata stays plaintext. When the pager is unavailable the reader can need whole-file memory. For a FIPS deployment verify the specific plugin build and startup checks on both JVM and native components. [Format and limitations](../reference/pluggable-storage.md#limits-to-know).

After restoring a copy, [rehearse a replica promotion](replication.md) to check that the new primary can read the files.
