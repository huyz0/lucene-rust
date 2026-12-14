# Migrate and roll back

Before moving a shard, answer two separate questions. Can the destination decode every segment? Can it also parse every setting, field type and query the application needs?

| Existing feature | Check before a move |
|---|---|
| Ordinary supported Lucene segments | Pin reader and writer versions. Test open, search, append and merge |
| Extended IVF or quantized graphs | Provision compatible readers or reindex into a supported destination mapping |
| Adaptive doc values | Follow the [rewrite instructions](../guides/doc-values.md#the-compatibility-trade-off) and verify all segments |
| Encrypted store | Verify key access and a compatible storage provider during restore |
| Stock Faiss files | Supported fields use the same files by default. Check [mapping limits and the layout of older segments](../guides/vector-search.md#the-faiss-engine) |

## Rehearse the return path

The [rolling procedure](../reference/operations.md#rolling-back) assumes ordinary compatible files. Switching the engine on a node does not convert private codecs. Changing a default affects future writes. A force merge cannot translate an unsupported field mapping to a different one.

Where a new mapping is required, build a destination index while source readers remain available. Copy documents with stable IDs, account for concurrent writes and deletes, and compare exact counts and sampled query results after catch-up. Switch the application alias only after validation. Retain the source and a way to reconcile writes made after cutover until the rollback window closes.

Test the same procedure on snapshots and all replica types. Stop if the destination cannot open a representative restored shard.

For a cluster that will contain both node types, [check the mixed-cluster rules](../guides/stock-compatibility.md) before the first relocation.
