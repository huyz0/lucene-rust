# Operate encrypted shards

Encryption is per-file AES-256-GCM with keys held in the JVM and an optional FIPS build ([format and limits](../reference/pluggable-storage.md#limits-to-know), [provider settings](../reference/pluggable-storage.md#in-opensearch-the-encrypted-store-type)). Choose the provider and key configuration before indexing: it cannot be changed in place.

- Every node that may receive the shard needs access to the same keys.
- A stale encrypted replica cannot reuse the ordinary footer comparison during recovery, so relocation copies the encrypted files again. Budget for that traffic.
- File names, sizes and OpenSearch commit metadata stay plaintext.
- Without the pager (`userfaultfd` missing) the reader can need whole-file memory.
- Restoring an old snapshot needs the historical keys it was written with.
- For FIPS, verify the plugin build and the startup checks on both the JVM and native sides.
