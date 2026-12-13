# Choose a storage path

![Local mmap → Operating system → Reader. Managed cache → Pager → Reader](../img/flow-storage.svg)

Every reader needs access to segment files. Start by identifying who owns those files, which component controls memory residency and whether another node must be able to open them.

| Requirement | Start with | Verify |
|---|---|---|
| Local files, ordinary text | Default `mmap` | Warm and first-touch latency |
| Local vector working set exceeds RAM | `page_cache_vectors` | Pager availability and vector refaults |
| Bound residency for more local files | `page_cache` | Whole-file bytes, faults and eviction rate |
| Encrypted OpenSearch shard | `index.store.type: encrypted` | Key access on every target node |
| Cached remote objects | Library `CachedBlobDirectory` | Version consistency, request count and download amplification |

For local text, the operating system already faults in pages on demand. Mapping a terabyte of files does not allocate a terabyte of resident memory. An explicit budget can be useful when a large vector walk competes with other workloads. It can also add work to each miss.

Keep the **storage reader** separate from the **retrieval policy**. `index.store.read_mode` selects how files are read. [Disk-aware IVF](../vectors/auto.md) prices scattered rerank reads when building a segment. A cache change cannot retrain existing codes.

[Local disk tuning](pager.md) · [Memory accounting](memory.md) · [Object-store library](objects.md) · [Encrypted shards](encryption.md)
