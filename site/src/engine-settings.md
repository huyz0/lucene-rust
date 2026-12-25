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
| `ACCELERATED_SIMD` | `avx512` | Caps the vector instruction set used for run-time kernel choices: `avx512` allows AVX-512 where the CPU has it, `avx2`, `neon` and `scalar` keep the build's baseline kernels. It cannot raise the level above what the CPU supports. An unknown value is ignored with a warning. | [Text search with AVX-512](reference/benchmarks/fts-avx512.md) |
| `ACCELERATED_INDEX_NICE` | `5` | How much lower than a search's the scheduling priority of an indexing thread is, as a nice increment (Linux). `0` leaves indexing threads at the priority of the thread that started them. | [The accelerated engine](reference/opensearch-engine.md) |
| `ACCELERATED_LIVE_INLINE_CHUNK` | `1024` | Realtime search: documents a buffer holds past its chunks before an indexing thread writes a chunk. `0` leaves chunks to the background warmer. | [Realtime search](guides/realtime.md) |
| `ACCELERATED_PACKS` | unset | Directories (a path list, as `PATH`) searched for language data packs by a build without `embedded-data`. | [Operating it](reference/operations.md#language-data-packs) |
| `MIMALLOC_PURGE_DELAY` | managed | The allocator's purge delay. By default the library keeps it at 0 while writes arrive and returns it to the allocator's default a few seconds after the last one; setting this variable pins it. | [Memory and storage](settings.md#memory-and-storage) |
| `PAGE_CACHE_FAULT_HANDLING` | faulting thread | `threads` serves page cache faults on handler threads; anything else serves them on the faulting thread. | [Storage and encryption](reference/pluggable-storage.md) |

Set them in the environment of the process that loads the library, for example to keep a node on AVX2 kernels
while you compare CPUs:

```sh
ACCELERATED_SIMD=avx2 ACCELERATED_INDEX_NICE=10 bin/opensearch
```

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
| `columns` | all readable | Names of the declared columns to read, for example `["ts", "host"]`. Columns not named are never decoded. |
| `filters` | none | A list of `(column, operator, value)` conditions that must all hold, evaluated on doc values inside the scan. Operators: `=`, `!=`, `<`, `<=`, `>`, `>=`, `in` (value is a list) and `is_null` (no value). Example: `[("status", ">=", 500), ("host", "in", ["web-1", "web-2"])]`. |
| `limit` | none | The most rows to return, applied in the scan, so it stops reading once reached. |
| `batch_rows` | `65536` | Rows per Arrow record batch (the unit the tool receives). Smaller batches use less memory per batch; larger ones have less per-batch overhead. |
| `dictionary` | `true` | Return `keyword` columns dictionary-encoded (each distinct string once, plus an integer per row pointing to it); `false` returns a plain string per row, which some tools handle faster. |
| `threads` | one per core, at most 8 | Threads that decode one stream; batches still arrive in document order. |
| `partition`, `partitions` | one stream | Split the segments into `partitions` shares and read share number `partition` (from 0). Run one reader per share in parallel, for example 4 Spark tasks with `partitions=4` and `partition` 0 to 3. |

Example in Python, reading only failed requests from two hosts:

```python
reader = t.scan(columns=["ts", "host"], filters=[("status", ">=", 500)], limit=1000, batch_rows=8192)
```

The Spark source takes `path`, `columns`, `table`, `partitions` and `batch_rows`
([Arrow, Python and Spark](guides/arrow.md#spark)).

## SQL engine

In the library the SQL engine runs with `SqlConfig`'s defaults:

| Field | Default | Plugin setting that sets it |
|---|---|---|
| `max_rows` | `10000` | `plugins.accelerated.sql.max_rows`: the most rows a statement may return; one more fails it, so add a `LIMIT` |
| `memory_limit` | `512mb` | `plugins.accelerated.sql.memory_limit`: what sorts, joins and aggregations of one statement may hold together; a statement that needs more fails |
| `worker_threads` | one per core | none: threads a statement's scans run on; `0` runs them on the calling thread |
| `target_partitions` | one per core | none: how many pieces the planner splits a scan into, so they can run in parallel |
| `plan_cache` | `true` | none: keep the plan of each statement shape (the statement with its literals replaced by parameters), so `WHERE id = 7` and `WHERE id = 9` are planned once |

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

Features are passed to Cargo. A FIPS build with the Arrow source and SQL, and no other defaults:

```sh
cargo build --release -p lucene-ffi --no-default-features --features fips,arrow-sql
```

[Build from source](building.md) has the other commands.
