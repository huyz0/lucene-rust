# Search hot paths in sbx

**Release blocked.** The first series' tuned build became the starting point for the [count and fetch follow-up](search-followup.md). This measures individual operations inside the plugin. See [the earlier HTTP trials](enhanced-search.md) for the separate node experiment.

## Setup

Local Linux sbx with six CPUs and 12 GiB RAM, Rust 1.97.1, JDK 25, a fixed 512 MiB heap and six active JVM processors. The Java harness ran directly against the distribution jars with native access enabled. The native library used the release profile with crypto and mimalloc. Each process read the same Java-written, single-segment index of 16,384 documents. Every second document matches the term. The 1 KiB binary stored values are mostly zeros and unusually compressible.

Each process ran four warmups and seven measured iterations per case. Tables show medians of six process medians per build. Each of the six build orders ran once. Wall ns/op divides elapsed time by total operations across workers, so lower means higher aggregate throughput. A fetch operation reads 100 ascending, alternate IDs. The harness checks totals, stored values and the number of native fetches. Java count uses Lucene with the query cache disabled. Native count uses a pre-encoded query. Term DF uses the specialized document-frequency path.

JVM B/op comes from worker thread allocation counters. This excludes native allocations, off-thread work and peak RSS. Scope tests have no active circuit breaker. There is no HTTP, shard fan-out, security policy, backpressure or request p95/p99 measurement here. A zero allocation result only describes the measured Java loop after warmup.

## Isolating contention

The [first series](search-hot.csv) compares the pre-optimization coordinator spike (before), Java changes alone (java_only) and those changes with 32 native scope locks (tuned). The baseline already includes removal of the REST shortcut and the earlier stored-run experiment. The Java changes reuse scope labels, counters and keys, avoid empty result arrays and reuse bounded scratch space for sorted prefetch IDs.

At 32 workers the Java changes alone reduced scope allocation from 296 to 136 B/op while time remained around 605 ns/op. With striped locks it fell to 218 ns/op. However, 100-document fetch rose from 33.57 to 36.97 microseconds/op. This motivated the second series.

All three timing columns are wall ns/op.

| Case | Workers | Before | Java changes | Tuned | JVM B/op before | JVM B/op tuned | Tuned wins vs before / 6 |
|---|---:|---:|---:|---:|---:|---:|---:|
| scope | 1 | 747.8 | 401.55 | 432.95 | 296 | 136 | 6 |
| java_count | 1 | 1007.4 | 995 | 965.3 | 4776 | 4776 | 5 |
| native_count | 1 | 1695.45 | 1668 | 1783.55 | 296 | 136 | 1 |
| native_term_df | 1 | 643.1 | 612.85 | 618.55 | 424 | 248 | 5 |
| prefetch100 | 1 | 330.05 | 274.95 | 257.35 | 416 | 0 | 6 |
| java_fetch100 | 1 | 507570.9 | 507858.9 | 508272.85 | 672152.2 | 672152.2 | 4 |
| native_fetch100 | 1 | 88986.7 | 89495.5 | 96341.5 | 129512.1 | 128936.1 | 0 |
| scope | 32 | 604.55 | 607 | 217.65 | 296 | 136 | 6 |
| java_count | 32 | 348 | 332.75 | 318.85 | 4776 | 4776 | 5 |
| native_count | 32 | 668.4 | 677.35 | 554.9 | 296.1 | 136.1 | 6 |
| native_term_df | 32 | 603.15 | 581.7 | 282.1 | 424 | 248 | 6 |
| prefetch100 | 32 | 221.7 | 207.5 | 204.25 | 416 | 0 | 4 |
| java_fetch100 | 32 | 123777.95 | 121995.5 | 125634.55 | 673150.5 | 673150.5 | 3 |
| native_fetch100 | 32 | 33567.9 | 35550.9 | 36973.25 | 133515 | 132939 | 1 |

The [standalone registry loop](scope-registry.csv) creates 131,072 scopes per round, looks up one in 64 tokens and removes every entry. Both variants use the same implementation with different bucket counts. The loop alternates order, discards one warmup and reports seven rounds. The isolated executable was compiled with rustc -O against the release lucene-util library and uses the system allocator. Its numbers isolate lock contention and do not project to full search speedups.

| Workers | One lock ns/op | 32 locks ns/op |
|---:|---:|---:|
| 1 | 126.51 | 124.48 |
| 8 | 357.27 | 75.16 |
| 32 | 496.95 | 72.68 |
| 64 | 531.49 | 88.20 |

## Fetch experiment

The [second series](search-fetch.csv) compares the same baseline, the first series' tuned build (striped) and the additional fetch changes (tuned). The last build reuses the prior bounded decompression buffer for nearby documents and reserves the first stored byte field together with its wire header. The one-lock baseline, striped build and fetch build had distinct SHA-256 prefixes 74165df03c9f, 01f126256918 and abcd0caf3d9a.

| Case | Workers | Before | Striped | Tuned | JVM B/op before | JVM B/op tuned | Tuned wins vs before / 6 |
|---|---:|---:|---:|---:|---:|---:|---:|
| scope | 1 | 720 | 439.2 | 413.4 | 296 | 136 | 6 |
| java_count | 1 | 941.6 | 936.65 | 942.35 | 4776 | 4776 | 3 |
| native_count | 1 | 1689.35 | 1799.75 | 1777.65 | 296 | 136 | 1 |
| native_term_df | 1 | 674.8 | 629.55 | 642.3 | 424 | 248 | 4 |
| prefetch100 | 1 | 334.65 | 277.25 | 265.25 | 416 | 0 | 6 |
| java_fetch100 | 1 | 504933.1 | 504555.45 | 505821.95 | 672152.25 | 672152.2 | 2 |
| native_fetch100 | 1 | 89002.05 | 96813.4 | 97497.35 | 129512.1 | 128936.1 | 0 |
| scope | 32 | 607.25 | 196.7 | 193.5 | 296 | 136 | 6 |
| java_count | 32 | 332.7 | 332.25 | 321.85 | 4776 | 4776 | 6 |
| native_count | 32 | 684.4 | 579.45 | 571.85 | 296.1 | 136.1 | 6 |
| native_term_df | 32 | 608.85 | 276 | 274.6 | 424 | 248 | 6 |
| prefetch100 | 32 | 233.25 | 196.8 | 199.8 | 416 | 0 | 5 |
| java_fetch100 | 32 | 121356.85 | 121601.6 | 118255.3 | 673152 | 673150.5 | 5 |
| native_fetch100 | 32 | 32474 | 37259.3 | 35213.15 | 133516.5 | 132939.75 | 3 |

The fetch experiment was discarded. It improved the 32-worker median relative to striped but lost to the baseline in three of six trials and in every single-worker trial. The retained striped build also regressed on generic single-worker counts and fetch in both series. The split suggests measuring the per-document bridge and decode costs independently before further changes. No claim of lower peak memory or production readiness follows from these tests.

## Run one build

From the repository root with the plugin prerequisites installed, use a dedicated index directory. Reuse it between JVMs for the same bytes.

```sh
cargo build --locked --release -p lucene-ffi --no-default-features --features crypto,mimalloc
gradle -p opensearch-plugin searchHotBench -PhotIndex="$PWD/target/search-hot-index"
cargo run --release --manifest-path benchmarks/rust-runner/Cargo.toml --bin scope_registry
```

The Gradle task builds the configured native library. For the recorded comparisons the same benchmark classes ran in separate JVMs with each previously built library selected via `-Daccelerated.library.path`. The CSV files preserve the per-process medians and build order.
