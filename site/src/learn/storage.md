# Choose a storage path

Local files are read through `mmap` as in stock Lucene. The pager is the addition: a managed page cache with a fixed budget that replaces the operating system's choice of which pages stay resident.

| Requirement | Setting | Notes |
|---|---|---|
| Local files, ordinary text | default `mmap` | Nothing to configure |
| Local vector working set exceeds RAM | `index.store.read_mode: page_cache_vectors` | Only vector files go through the pager |
| Bound residency for more local files | `page_cache` | Whole-file bytes count against the budget |
| Encrypted shard | `index.store.type: encrypted` | See [encrypted shards](encryption.md) |
| Object store | library `CachedBlobDirectory` | See [versioned objects](objects.md); in OpenSearch it reads searchable snapshots, with OpenSearch's file cache as the store |

- The cache budget is the node setting `indices.store.page_cache.size` (default 1 GB, shared by all indices). It needs `userfaultfd`; without it the shard silently stays on `mmap`, so check the `page_cache` section of `GET /_plugins/accelerated/stats` before reading any timing.
- The pager shares accounting with indexing buffers, so a larger cache can change write pressure.
- Repeated refaults with evictions mean the working set does not fit or other indices compete. First-pass faults are expected.
- Mapping a terabyte with `mmap` does not make a terabyte resident; use the pager only when a large vector walk competes with other work. Each miss costs more than an `mmap` fault ([measured against mmap](../reference/pluggable-storage.md#against-mmap)).
- `index.store.read_mode` is the storage reader. Disk-aware IVF prices scattered rerank reads when a segment is built ([automatic selection](../vectors/auto.md)); changing the cache cannot retrain existing codes.
