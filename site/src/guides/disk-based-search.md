# Disk-based text search

A full-text index does not have to fit in memory. The postings, the term blocks, the stored fields and
the doc values are files, and a query reads only the parts it needs. This page says what the plugin
does with those files, what has to stay in memory, how to bound and tune it, and what is not provided.

Settings: [Memory and storage](../settings.md#memory-and-storage) and
[Doc values, codecs and merges](../settings.md#doc-values-codecs-and-merges). Background:
[Storage and encryption](../reference/pluggable-storage.md).

## What ships

| Capability | Status |
|---|---|
| Search an index larger than memory from a local disk (EBS, local NVMe), through the operating system's page cache | **Default.** Every shard is memory-mapped, as stock `mmapfs` and `hybridfs` are. |
| The same, through the plugin's own page cache with one hard memory budget | **Opt-in** per index (`index.store.read_mode`). Wins for vectors under memory pressure; for text it is about the same or slightly slower, so it is not a text feature. |
| Smaller files to read: BP document reordering, zstd term blocks, paged zstd stored fields | **Opt-in**, per index. |
| Bounded native memory for searches | **On.** Searches are charged to the `request` breaker and a node-wide off-heap limit. |
| Searching an index that lives in a snapshot repository (S3, GCS, Azure, a file system) | **Searchable snapshots, as on stock.** OpenSearch's file cache keeps blocks on local disk; native search reads through it ([below](#searchable-snapshots)). |
| Remote-backed storage (segments and translog uploaded to a repository) | **As on stock.** The shard is searched from local disk. |

So the answer to "can it search a text index on disk that is bigger than RAM?" is yes, as stock
OpenSearch does, with the changes below. An index that lives in S3 is searched as a searchable
snapshot.

## How a query reads the disk

A text query touches, in order: the term index (`.tip`), the term blocks of the query's terms (`.tim`),
the start of their postings (`.doc`, and `.pos` for phrases), norms for scoring, then the stored fields
(`.fdt`) of the page of hits to return. Readers announce the blocks they are about to read, so a cold
query asks the disk for them together rather than one at a time.

With the default `mmap` mode the files are mapped and the kernel keeps what was touched. That memory is
page cache, not process memory: the kernel gives it back under pressure, and it is not counted against
the JVM heap or the plugin's off-heap limit. A node therefore needs memory for the working set of
queries, not for the index. Vector files are advised `random` so a graph walk does not read 128 KiB
around every hop; other files keep the operating system's default
([read advice](../reference/pluggable-storage.md#read-advice-for-mapped-files),
`indices.store.mmap.read_advice`).

## What stays in memory and what is read from disk

| Data | Files | In `mmap` mode | In `page_cache` mode |
|---|---|---|---|
| Term index, norms, stored-fields index, points index, live docs, segment metadata | `.tip`, `.nvd`/`.nvm`, `.fdx`, `.kdi`, `.liv`, `.si` and similar | mapped; hot ones stay in page cache | read whole at open and held outside the budget |
| Term blocks, postings, positions | `.tim`, `.doc`, `.pos`, `.pay` | mapped, read on demand | paged on demand within the budget |
| Stored fields (`_source`) | `.fdt` | mapped; advised `auto` (random when the file is larger than an eighth of available memory) | paged on demand within the budget |
| Doc values and points | `.dvd`, `.kdd` | mapped, read on demand | paged on demand within the budget |
| Vector data | `.vec`, `.vex`, `.veq`, `.ivp`, `.ivv` | mapped, advised random | paged; graphs and codes pinned when at most an eighth of the budget |
| Caches the query phase builds | per-segment query cache, decoded sort columns | native memory, bounded ([below](#memory-bounds)) | same |
| Buffered documents | indexing buffer | native memory, `breaker.indexing_buffers.limit` | same |

Two cautions on the first row. A compound (`.cfs`) segment is read into memory instead of mapped while a
native reader holds it, and OpenSearch's small, freshly flushed segments are usually compound, so many
small segments cost real memory until they merge
([Operating it: memory](../reference/operations.md#memory)).
And the whole-file reads are small next to postings, but they grow with the number of terms and
documents: plan for them when you choose a budget.

## Memory bounds

- `indices.memory.off_heap.limit` bounds everything the library holds outside the heap. A native search
  that would pass it fails with a 429 instead of taking the node down.
- Each native search, aggregation and rescore is charged to the `request` circuit breaker while it runs,
  and fails with a `circuit_breaking_exception` at its next checkpoint when refused. Fetching a large
  document charges the breaker for the document too.
- In `page_cache` mode, resident page bytes are charged to the `indexing_buffers` breaker (never
  refused), whose default limit includes the budget, and `GET /_plugins/accelerated/stats` reports the
  cache under `page_cache`: budget, resident and whole-file bytes, faults, refaults, evictions, read
  errors and fault time.

## Choosing a read mode

Leave it at `mmap` unless you have measured a reason. The page cache exists for the case where the index
is larger than the memory you can give it and the queries are vector searches, or where you need a hard
cap on resident bytes. Measured against `mmap` on one index, one thread, 4 vCPUs
([the full table](../reference/pluggable-storage.md#against-mmap)):

| Workload (mean latency per query, cold / hot) | `mmap` | `page_cache` |
|---|---|---|
| Full-text, 3M documents, 1 GiB, no memory limit | 7.1 / 5.7 ms | 6.5 / 5.9 ms |
| Full-text, same index in 400 MiB | 6.5 / 6.4 ms | 6.7 / 6.6 ms |
| 2000 tenants, 3M documents, 300 MiB | 220 / 101 us | 287 / 96 us |
| 2000 tenants, 150 MiB | 310 / 244 us | 315 / 306 us |
| HNSW, 500k vectors, 128 MiB | 35 / 37 ms | 11.3 / 11.2 ms |

For text the two are within a few percent when the index fits, `page_cache` holds less memory (a third
less with tenants), and under pressure it is 3 to 25% slower. The kernel sees which pages a query
touches; the pager sees only faults and the readers' prefetch hints, so it cannot tell a page in use
from an idle one. `page_cache_vectors` pages only the vector files and leaves text on `mmap`, which is
the right choice for an index with both.

A cold first touch costs 0 to 30% more in `page_cache` mode, and the mode needs `userfaultfd`: recent
kernels default `vm.unprivileged_userfaultfd` to 0, so an unprivileged container commonly cannot use
it. Such a node keeps every index mapped and says so at startup. Encrypted shards always read through
the page cache.

## Making the files smaller

Fewer bytes on disk are fewer bytes to read and to cache. All of these are opt-in per index, and each
says whether stock OpenSearch can still read the index.

| Setting | Effect | Stock can read it | Cost |
|---|---|---|---|
| `index.merge.reorder.enabled` (BP reordering) | postings about 6% smaller; text queries 1.13 times faster | yes | forced merges about 3 times as long; ascending numeric sorts on time-ordered data regress |
| `index.codec.terms_compression: zstd` | term blocks compressed with a trained dictionary | no | wildcard walks up to 2 times slower, merges 2 times slower |
| `index.codec.stored_fields.page_aligned` | paged zstd stored fields: 16 KiB chunks that never cross a page, so a fetch reads whole pages | no | part of the [logs preset](../reference/logs-preset.md) |
| `index.codec.stored_fields.recompress_on_merge` | merged stored fields 9 to 28% smaller | yes (same LZ4 format) | about 14% of logs indexing throughput |

On the logs preset, paged zstd stored fields take the stored text from 636 to
315 MiB and zstd term blocks save 38 MiB; the preset stores the events in 60% of the default's space
([Logs preset](../reference/logs-preset.md)). The measurements for each setting are in the
[settings defaults review](../reference/benchmarks/settings-defaults.md).

## Tuning

1. Start with `mmap` and give the node memory for the working set of queries after the heap. Watch major
   faults and device reads, not only latency.
2. Cap the plugin's own memory: leave `indices.memory.off_heap.limit` at `auto`, or set it, and size the
   `request` breaker for your heaviest aggregation.
3. On a volume capped in IOPS and bandwidth (EBS gp3 caps at 3,000 IOPS and 125 MB/s), the waste of
   readahead is what limits throughput. Set per-extension advice with `indices.store.mmap.read_advice`
   (for example `fdt:random` for large stored fields); a small randomly advised file is read in once when
   a shard opens (`indices.store.mmap.warm_random`, default on).
4. If the node is under memory pressure and runs vector search, set `index.store.read_mode` to
   `page_cache_vectors` and size `indices.store.page_cache.size` (default 1 GB). Leave about 15% of a
   hard memory limit free: in-flight reads and whole-file reads are outside the budget.
5. If you can rebuild an index, sort it by tenant or time ([Partitions](partitions.md)), so one tenant's
   postings and stored fields are a contiguous run and a cold tenant's pages age out while a hot one's
   stay.
6. To shrink what must be cached, enable BP reordering (it is stock-readable) before the zstd formats,
   which are not.

## Searchable snapshots

A `remote_snapshot` index needs a node with the `warm` role and `node.search.cache.size`, as on stock.
OpenSearch's read-only engine opens it; native search reads it page by page through the shard's own
`IndexInput`, so OpenSearch's file cache (8 MiB blocks on local disk) does the fetching and eviction.
What differs:

- Native pages (64 KiB, read ahead to 256 KiB) are kept in memory within `indices.store.page_cache.size`,
  so repeated reads skip the file cache: over the bench below the file cache saw about 4,300 hits for
  the plugin against 930,000 for stock, for the same 0.44 GB of blocks.
- Without `userfaultfd` (a seccomp policy, not Linux) native search does not open such shards, and
  queries run on OpenSearch's path.

1M documents, one shard, a file-system repository, a fresh node with the OS page cache dropped, 4 cores:

| | stock | plugin |
|---|---|---|
| first request of 63 shapes, total | 7.7-8.0 s | 4.2-4.5 s (1.63x geomean) |
| repeated requests, geomean | | 2.0-2.1x faster |

A repository with real network latency (S3) adds the same block fetches to both, so the cold gap
narrows there; not measured.

## Object store reader (library only)

The storage library reads an object store by range through a page cache with an NVMe tier
(`CachedBlobDirectory`), and an encrypting wrapper stores ciphertext pages on the NVMe and decrypts a
page once as it enters memory. Pages are 256 KiB by default, whole and fixed; a miss also fetches the
rest of an aligned download window sized from measured latency and throughput; file lengths come from the
listing, so opening a file sends no length request. With injected latency of 30 ms and 100 MB/s per
request, over one 1M-document segment, a cold open takes about 4.5 round trips, a term or boolean query
about 2.5, a phrase 3.5 to 5.5, and fetching the top 10 hits 2.5 to 5.
The backend supplies only the blob store (list, ranged read, upload, delete); there is no
backend-specific reader in the index code.

In the plugin this reader serves searchable snapshots, with OpenSearch's file cache as its store
(above); it has no backend of its own there. Those numbers come from a simulated store, not a real S3
or a cluster.

## Caveats

- `page_cache` is not faster for text. It is for vectors and for hard memory caps.
- The zstd term blocks and paged stored fields are own formats: an index that uses them cannot be opened
  by stock OpenSearch until it is reindexed.
- BP reordering makes a forced merge about 3 times as long and gives up the order of documents on
  arrival, which hurts ascending sorts on time-ordered data.
- No measurement here is from a production host or from EBS; the page cache numbers are from a 4 vCPU
  virtual machine and vary by about 10% between runs.

