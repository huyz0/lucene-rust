# Engine settings

When you [use the library directly](integrations.md), the process opening the index controls how the engine runs. Use this reference for environment variables, library loading, Arrow and SQL options, and the Cargo features available at build time.

Inside OpenSearch, the same engine is configured by index and node settings instead. Those are on
the [plugin settings](settings.md) page, and each of them says which engine behaviour it controls.

| | Engine settings (this page) | [Plugin settings](settings.md) |
|---|---|---|
| Where they are set | the process environment, a JVM system property, a build feature, or an option of the call | `opensearch.yml`, the cluster settings API, or index settings |
| Who reads them | the native library, in any host | the OpenSearch plugin |
| Apply to | every use of the library in the process | a node, or an index |
| Changed at run time | no: an environment variable is read once, on first use | index and node settings marked *dynamic* |

Environment variables set on an OpenSearch node reach the library too, so the first table applies to the plugin
as well; the plugin has no setting of its own for them.

## Environment variables

Read once, when the library first needs them, then cached. A change needs a process restart.

| Variable | Default | What it does | Feature guide |
|---|---|---|---|
| `ACCELERATED_SIMD` | `avx512` | Caps the vector instruction set used for run-time kernel choices: `avx512` allows AVX-512 where the CPU has it, `avx2`, `neon` and `scalar` keep the build's baseline kernels (on aarch64 that also turns off SVE, SVE2 and i8mm detection). It cannot raise the level above what the CPU supports. An unknown value is ignored with a warning. | [Text search with AVX-512](reference/benchmarks/fts-avx512.md) |
| `ACCELERATED_INDEX_NICE` | `5` | How much lower than a search's the scheduling priority of an indexing thread is, as a nice increment (Linux). `0` leaves indexing threads at the priority of the thread that started them. | [The accelerated engine](reference/opensearch-engine.md) |
| `ACCELERATED_LIVE_INLINE_CHUNK` | `1024` | Realtime search: documents a buffer holds past its chunks before an indexing thread writes a chunk. `0` leaves chunks to the background warmer. | [Realtime search](guides/realtime.md) |
| `ACCELERATED_PACKS` | unset | Directories (a path list, as `PATH`) searched for language data packs by a build without `embedded-data`. | [Operating it](reference/operations.md#language-data-packs) |
| `MIMALLOC_PURGE_DELAY` | managed | The allocator's purge delay. By default the library keeps it at 0 while writes arrive and returns it to the allocator's default a few seconds after the last one; setting this variable pins it. | [Memory and storage](settings.md#memory-and-storage) |
| `PAGE_CACHE_FAULT_HANDLING` | faulting thread | `threads` serves page cache faults on handler threads; anything else serves them on the faulting thread. | [Storage and encryption](reference/pluggable-storage.md) |

Two more exist for diagnosis and are not meant for production: `ACCELERATED_LIVE_TIMING` (any value)
prints the count, total and worst time of each realtime search phase to standard error every five
seconds, and `ACCELERATED_NO_SEAL` (any value) turns off sealing of full postings blocks in the
writer's buffer.

## Loading the library

| Host | How the library is found |
|---|---|
| OpenSearch plugin | the copy bundled in the plugin zip, or the file named by `-Daccelerated.library.path` (for a custom build); see [Operating it](reference/operations.md) |
| Python (`lucene_arrow`) | the `LUCENE_ARROW_LIB` environment variable, else the copy `pip install` bundled with the module, else `liblucene_ffi.so` on the loader path |
| Spark connector | the `lucene.native.library` JVM property, else the `LUCENE_NATIVE_LIBRARY` environment variable |

## Arrow source options

Options of one scan; the Arrow source has no node-wide settings. The full request format is in
[The index as an Arrow source](reference/arrow-source.md); the guide is [Arrow, Python and Spark](guides/arrow.md).

| Option | Default | What it does |
|---|---|---|
| `columns` | all readable | Columns to read; pruned inside the scan. |
| `filters` | none | Comparisons (`=`, `!=`, `<`, `<=`, `>`, `>=`, `in`, `is_null`) run on doc values. |
| `limit` | none | Rows to return, applied in the scan. |
| `batch_rows` | `65536` | Rows per record batch. |
| `dictionary` | `true` | Return keyword columns as dictionaries; `false` returns plain strings. |
| `threads` | one per core, at most 8 | Threads that decode one stream; batches still arrive in document order. |
| `partition`, `partitions` | one stream | Read a share of the segments, for a consumer that reads several streams at once. |

The Spark source takes `path`, `columns`, `table`, `partitions` and `batch_rows`
([Arrow, Python and Spark](guides/arrow.md#spark)).

## SQL engine

In the library the SQL engine runs with `SqlConfig`'s defaults:

| Field | Default | Plugin setting that sets it |
|---|---|---|
| `max_rows` | `10000` | `plugins.accelerated.sql.max_rows` |
| `memory_limit` | `512mb` | `plugins.accelerated.sql.memory_limit` |
| `worker_threads` and `target_partitions` | one per core | none |
| `plan_cache` | `true` | none |

Python's `Table.sql` uses these defaults. The plugin's timeout, direct path and enabled switch have no
library counterpart. See [SQL](guides/sql.md).

## Build features

What a build of the library (`liblucene_ffi`) contains is chosen with Cargo features.

| Feature | Default | What it adds |
|---|---|---|
| `arrow`, `arrow-sql` | off | The Arrow C stream source, and with `arrow-sql` the SQL engine over it. Not in the plugin's library. |
| `spark` | off | The JNI entry points of the Spark connector. |
| `crypto` or `fips` | `crypto` | AWS-LC for the encrypted store, or its FIPS 140-3 module (build with `--no-default-features`). |
| `embedded-data` | off | Language dictionaries compiled in (about 22 MB larger), so no pack directory is needed. |
| `analysis-icu`, `-kuromoji`, `-nori`, `-smartcn`, `-stempel`, `-morfologik`, `-phonetic` | on | The Lucene analysis modules a mapping can name. |
| `js` | off | `lang: "js"` scripts. |
| `mimalloc` | off | The allocator tuned for the node; the plugin build and `scripts/lr build` turn it on. |

[Build from source](building.md) has the commands.
