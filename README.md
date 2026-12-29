# Lucene-RS

**A native reimplementation of Apache Lucene with features beyond it, readable with SQL and Arrow, and runnable inside OpenSearch.**

[Documentation](https://zeroio.github.io/lucene-rust/) ·
[The engine](https://zeroio.github.io/lucene-rust/engine.html) ·
[Features beyond Lucene](https://zeroio.github.io/lucene-rust/guides.html) ·
[Integrations](https://zeroio.github.io/lucene-rust/integrations.html) ·
[Performance](https://zeroio.github.io/lucene-rust/performance.html)

Lucene-RS is a port of Apache Lucene (pinned at 10.6.1) to native code, ported by on-disk format: the
files it writes are ordinary Lucene segments, and it reads the ones Lucene wrote. On top of the port it adds
what Lucene does not have: realtime search, IVF and disk HNSW vector indexes, columnar doc values, Seismic
sparse retrieval, a demand pager with encrypted storage, an aggregation segment cache, SQL and an Arrow
source. It is a Cargo workspace with one crate per Lucene module boundary.

Ways to run it:

- **OpenSearch plugin** (`accelerated-search`): runs a shard's query phase, aggregations, stored-field reads, indexing and
  merging on the engine, loaded through Java's Foreign Function & Memory API, for OpenSearch 3.9.0. It is a drop-in
  for the stock k-NN, neural-search, sparse-search and ml-commons APIs, falls back to OpenSearch for whatever it
  does not handle, and removing it leaves a normal index.
- **SQL**: read-only SQL over an index, as `POST /_plugins/accelerated/sql` in OpenSearch and as `Table.sql` from Python.
- **Arrow, Python and Spark**: an index as Arrow record batches for pyarrow, Polars, DuckDB and Spark 4.0, with filters
  and projections pushed into the index scan.
- **The crates** as a library with no JVM.

Highlights, measured against stock (details and caveats on the [performance page](https://zeroio.github.io/lucene-rust/performance.html)):

- **Faster**: native search beats stock on most request shapes; log dashboards that bucket and summarise numbers run
  several times faster; indexing CPU drops by about 40% on log-shaped documents.
- **Leaner**: optional columnar doc values, zstd stored fields and leaner sequence numbers cut disk size; one page cache
  and explicit memory budgets bound memory.
- **Drop-in**: the k-NN, neural-search, sparse-search and ml-commons APIs under their stock names, with opt-in IVF and
  disk HNSW vector indexes, and optional AES-256-GCM encrypted storage with a FIPS 140-3 build.
- **Reversible**: in OpenSearch, one node setting returns a node to OpenSearch's own engine, with no reindex.

## Quick start: the OpenSearch plugin

Requirements: OpenSearch **3.9.0**, Linux x86_64 or aarch64 (glibc 2.34+), the JDK bundled with
OpenSearch (25).

```sh
scripts/lr build                                # native library and the plugin zip
bin/opensearch-plugin install file:///path/to/accelerated-search-0.1.0.zip
echo '--enable-native-access=ALL-UNNAMED' > config/jvm.options.d/accelerated-search.options
```

Settings: [plugin settings](https://zeroio.github.io/lucene-rust/settings.html) in OpenSearch, [engine settings](https://zeroio.github.io/lucene-rust/engine-settings.html) for the library on its own. Restart the node, then `GET /_plugins/accelerated/stats` shows how many searches ran natively and,
per reason, how many fell back. The [documentation](https://zeroio.github.io/lucene-rust/) covers
the feature matrix, settings, compatibility with stock, operations, upgrades and rollback.

## Performance

Measured on a 4-core cloud machine against stock OpenSearch 3.9.0, stock Apache Lucene 10.6 and the engine on its own
(no JVM, no OpenSearch). The plugin's numbers include OpenSearch's own request path, which both stock and the plugin pay:
about 0.4 ms per search and about 12 CPU-seconds per million documents indexed. The engine-only numbers show what is left
without it.

| | OpenSearch to plugin | Engine alone |
|---|---|---|
| Search, 195 request shapes (geometric mean) | 1.76x faster, 1.83x less CPU (1.27x with direct search off) | 2.8x over OpenSearch for the engine's share of a request; 2.7x over Lucene on 87 query shapes |
| Indexing, log documents (warm) | 1.4x docs/s, 0.64x the CPU | 2.2-2.9x Lucene's writer, same index size |
| k-NN, neural, hybrid, rerank | 1.15-3.2x | HNSW 1.4-1.9x Lucene |
| Highlight on long documents | 19x | |

Weak spots, measured: percentile aggregations about 1.1x, cheap bucket aggregations over REST around 1.0x, an hourly `date_histogram` with a filter 0.6x,
the plain highlighter and `has_child` queries below 1.0x, and end-to-end indexing capped near 1.3-1.5x by OpenSearch's bulk path. The
[performance page](https://zeroio.github.io/lucene-rust/performance.html) has the tables, what was re-measured and what was reused, and how to rerun each.

## Repository layout

| Path | Contents |
|---|---|
| `crates/` | Cargo workspace: one crate per Lucene module boundary, plus the engine and the C-ABI library |
| `opensearch-plugin/` | the Java plugin, its tests and end-to-end drivers |
| `fixtures/` | Java generators and the real-Lucene bytes the differential tests read |
| `benchmarks/` | benchmark harnesses and corpus builders |
| `scripts/` | gates, benchmarks, verification, and `scripts/lr`, the one entry point for build and test |
| `docs/` | reference documentation, the parity ledger and the Lucene class inventory |
| `site/` | the documentation site (mdBook), published to GitHub Pages |

## Build and test

```sh
scripts/fetch-data.py        # dictionaries and other generated data the repository does not store
scripts/lr doctor            # what this machine has and lacks
scripts/lr test quick        # static checks and the unit tests of the crates you changed
scripts/lr test full         # the whole gate and every OpenSearch node proof
cargo bench --workspace      # criterion microbenchmarks of the decode hot loops
```

`AGENTS.md` is the short orientation for contributors and coding agents; the documentation site's
Contributing page lists the rules the gates enforce.

## License

Apache-2.0. This is a derivative work of Apache Lucene; see `LICENSE` and `NOTICE`.
