# Migrate and roll back

Standard Lucene segments move freely between stock and accelerated nodes. These features need a compatible reader on the destination:

| Feature | Before a move |
|---|---|
| Ordinary supported Lucene segments | Pin reader and writer versions; test open, search, append and merge |
| Extended IVF or quantized graphs | Provision compatible readers or reindex into a supported mapping |
| Adaptive doc values | [Rewrite stock-readable](../guides/doc-values.md#the-compatibility-trade-off) and verify every segment |
| Encrypted store | Key access and a compatible storage provider during restore |
| Stock Faiss files | Supported fields use the same files by default; see [mapping limits and older segments](../guides/vector-search.md#the-faiss-engine) |

- Switching the engine on a node does not convert private codecs. Changing a default affects only future writes. A force merge cannot turn an unsupported field mapping into another one.
- The [rolling procedure](../reference/operations.md#rolling-back) assumes ordinary compatible files.
- Where a new mapping is required, build a destination index while the source stays readable, copy with stable IDs, reconcile writes made after cutover, then switch the alias. Keep the source until the rollback window closes.
- Mixed stock and plugin clusters: [rules and known gaps](../guides/stock-compatibility.md).
