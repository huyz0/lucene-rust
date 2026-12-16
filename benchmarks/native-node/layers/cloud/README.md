# Native fetch on a secured standard engine

The [plugin follow-up](plugin/README.md) measures visitor replay, hit allocation, query encoding, source-disabled reads and buffer ownership against stock.

The single-shard listener tried to plan a batch **before OpenSearch had selected the documents**. In the original 100-hit case every hit used the native reader but none used the native batch API. Moving the plan to the first eligible read cut the measured number of Panama calls from 202 to 7. Security stayed in the read path.

**Decision** Keep the planning fix on the spike. The [long HTTPS comparison](results/long-summary.csv) found 0.995× Java-fetch throughput with 2.2% more paired server CPU despite full batch utilization. The 64-client NodeClient improvement merits further isolation. No variant has enough consistent evidence for an isolated performance PR.

## What changed

In the bundled OpenSearch 3.9.0 SearchService bytecode the query-and-fetch shortcut constructs SearchOperationListenerExecutor at offset 7 and calls shortcutDocIdsToLoad at 14. The distributed fetch lambda sets IDs at 75 before constructing the listener at 86. The plugin still plans immediately when IDs exist. Otherwise the outer fetch stores a one-shot callback, consumes it before replay and drops it on success or failure. Nested reads cannot consume the outer plan. The reader still matches the exact leaf and requested ID. Missing plans, singletons, derived source, large frames and unsupported readers retain their existing paths.

Use the delta of `accelerated_batched_fetches` divided by the delta of `accelerated_fetches` on a quiet node. Both count documents. A zero denominator means no native reads. Sequential and batched counts can overlap. [Routing probes](results/routing.txt) show zero batch frames before the fix, then 100 frames per page with no singles over NodeClient, HTTPS and gRPC. The 32-document implementation filled four buffers, averaging 25 documents. The combined prototype filled one. Before the fix the two calls per hit were a read and a free. Afterward the node made four batch calls and one prefetch plus two calls common to the Java-fetch control.

## How much can the plugin explain?

[Two short baseline blocks](results/baseline.csv) on the original revision reproduced the broad pattern at 64 clients. The geometric mean of paired throughput ratios was 4.86× for standalone Rust and 3.07× through FFM relative to sequential Java Lucene. The enhanced node relative to stock reached 0.875× with Java fetch and 0.879× with native fetch. Native versus Java fetch within the enhanced node was 1.005× (0.894–1.130 across the two forks). The headline 0.88× was already present with native fetch disabled.

These are different workloads. The FFM runner explicitly plans batches over a reader. NodeClient goes through authentication context, query translation, scheduling, fetch visitors and SearchHit creation. An additive cost common to both arms can dilute an advantage toward parity. A reversal requires differential work, contention or measurement error. Client networking is outside the NodeClient loop. The short screen used 2.5 s warmups per route and arm, then one second per cell. Count controls at eight clients ranged from 0.91× on NodeClient to 1.28× over gRPC despite no fetch. One stock HTTPS cell was still warming. Treat these as screening data.

### Separating installation, query routing and fetch

[Isolation runs](results/isolate-summary.csv) used the candidate with the two index settings toggled independently in the same JVM. The two digits in the raw results are query then fetch. Stock has the benchmark endpoint and Security but no accelerated plugin. Each JVM warmed for 60 seconds. The four settings ran in seeded order then reverse, ten seconds per setting per pass. Stock used eight matching windows. The second block reversed both the process and settings orders. Every one of the 47,238,600 native document reads in the combined measurement windows including worker warmups was replayed from a batch. This run preceded moving the identical prefetch method to the enclosing plugin class for the Java size check.

| 64-client NodeClient pages | First JVM, pages/s | Second JVM, pages/s | Relative to stock by block |
|---|---:|---:|---|
| Stock | 11,241 | 8,797 | 1.000 / 1.000 |
| Installed, both disabled | 11,244 | 8,421 | 1.000 / 0.957 |
| Native query, Java fetch | 10,302 | 8,959 | 0.917 / 1.018 |
| Java query, native fetch | 12,001 | 8,287 | 1.068 / 0.942 |
| Native query and deferred native fetch | 12,194 | 10,005 | 1.085 / 1.137 |

The plugin missed a batching opportunity. The data do not establish a fixed plugin penalty. The individual switches changed sign across blocks. Together they beat stock on throughput and CPU in both blocks, but the stock median moved 22% and first-block p99 barely moved (16.41 to 16.33 ms). A setting change inside a warmed JVM is a different test from a binary comparison across processes. Control counts ran cold after pages and show pronounced first-window effects. The two blocks cannot establish production capacity.

### HTTPS confirmation at 32 clients

[Original](results/https-original.csv) and [candidate](results/https-candidate.csv) each used a fresh JVM, four 10-second warmups and six counterbalanced native/Java fetch pairs of 15 seconds per arm. These reproduce the previous confirmation duration. The order was randomized with a fixed seed. Both use accelerated query. The data do not support promoting the change to main.

| Binary | Native wins | Throughput ratio and 95% interval | p95 / p99 latency ratios | Median CPU ms, Java / native |
|---|---:|---:|---:|---:|
| 9c5167d79 | 1/6 | 0.945 (0.890–0.990) | 1.084 / 1.164 | 0.552 / 0.588 |
| Deferred planning | 1/6 | 0.974 (0.934–1.029) | 1.074 / 1.075 | 0.503 / 0.527 |

The original 5.5% throughput loss is close to the local 5.4% result. The gap narrowed by 2.9 percentage points in the second session. These are within-binary comparisons with different JVMs and changing Java control rates. They do not establish a 2.9-point causal effect. The candidate count control moved by −21% in a single cold pair. The original recorded 65,204 µs of aggregate throttle time in measurement windows and the candidate recorded zero. The six-pair confirmation verifies native fetch counts. Batch occupancy for this comparison comes from separate routing probes. The later long wire run also verifies batch occupancy per window. NodeClient retains its 15-second endpoint cap.

### Long HTTPS confirmation with batch accounting

The candidate completed 9,055,403 timed requests at 32 clients. Each of two fresh JVMs had 60 seconds of warmup and five randomized pairs of 120 seconds per arm. Five pairs ran native first and five ran Java first. Only the external benchmark worker wait was extended. All 453,566,400 native reads in page measurement windows including worker warmup were batched, with zero singles or accelerated errors. Aggregate cgroup throttling was 115,014 µs over those windows.

| Metric | Java fetch median | Native fetch median | Paired native / Java (95% interval) |
|---|---:|---:|---:|
| Pages/s | 3,813 | 3,781 | 0.995 (0.980–1.011) |
| Mean ms | 8.275 | 8.344 | 1.005 (0.990–1.021) |
| p50 ms | 7.931 | 7.967 | 1.007 (0.993–1.023) |
| p95 ms | 11.742 | 11.995 | 1.001 (0.968–1.032) |
| p99 ms | 17.379 | 17.482 | 0.998 (0.957–1.039) |
| Server CPU ms/request | 0.536 | 0.540 | 1.022 (1.000–1.043) |
| Process high-water RSS MiB | 2,616 | 2,616 | 1.000 (1.000–1.000) |

Native won two of ten pairs. The [two JVMs](results/long-pairs.csv) yielded 1.013× and 0.978× throughput. The pooled interval resamples pairs within each JVM and conditions on those JVMs. It cannot capture the uncertainty of choosing a different machine. RSS is cumulative within a JVM. Short count-only controls moved in opposite directions (0.812× and 1.090×). We can rule out missed batches on this page. Neither the counter nor a faster isolated reader implies an end-to-end gain. The benchmark still has a single client CPU and the server still builds, filters and transmits every hit.

## Contributions of the experimental paths

[Patch](variants.patch) is against 9c5167d79. It preserves the prototypes outside the shipped plugin. [Micro results](results/micro-summary.csv) compare each variant with the same experimental binary using deferred planning, generic frames, heap replay and 32 documents / 64 KiB. Values are geometric means of the paired ratios over seven equally weighted cases and two fresh JVMs each. They measure stored-field retrieval and replay on synthetic Lucene binary values. They cannot be added or applied to node throughput.

| Change | Relative throughput | Interpretation |
|---|---:|---|
| Compact binary headers for ordinary ID and source values | 1.098× | Keeps field numbers, order and generic encoding for other types. Saves 1,012 output bytes per 100-hit page in the combined probe. |
| Sorted block lookahead within a fill | 0.923× | The existing bounded decompressor cache survives across fills. Fewer decodes saved little output. |
| Skip prefetch hint | 1.031× | Warm local files only. Keep hints for other storage. |
| Skip sorting already ordered IDs and avoid singleton tails | 1.031× | Small and noisy. |
| Adaptive batch capacity | 0.818× | Uses observed document size, planned hits and active batches. Retain the smaller fixed cap. |
| Java-owned direct buffer reused across fills | 0.949× | Removes the frame copy, still needs visitor ownership. |
| Direct buffer plus lightweight binary input | 0.933× | 0.983× relative to direct alone. |
| Defer large unused values on source-disabled reads | 1.137× | 2.00× on scattered 16 KiB ID-only, still supports late reads. |
| Combined, heap replay | 1.199× | 0.65× on sequential 64 KiB documents. |
| Combined, direct replay | 1.254× | 1.12× on 100 sequential 1 KiB documents. |

The [capacity sweep](results/grid-summary.csv) crossed 32, 64, 128 and 256 documents with 64, 128, 256 and 512 KiB. Even the duplicate 32/64 control moved by 4.9%. The 256 KiB configurations regressed sharply. Check scratch growth at the retention threshold with ID storage included before attributing that to memory bandwidth. The prototype reduces capacity at 8 and 32 concurrent batches and charges the request breaker before allocation. Active batch count is a proxy for pressure. It does not measure free memory. A confined arena closes at fetch end. No native pointer escapes a downcall. The existing encoder already writes into caller storage. Reusing the decoder cache and Java scratch avoids another persistent Rust output vector.

## Where time and bytes go

[Agent measurements](results/phases.csv) are from separate runs at eight clients. Times below are microseconds of worker CPU per 100-hit NodeClient request. The agent measures exclusive time within its hooks. Probe cost grows with call count. The rows are diagnostic, especially the 202-call arm.

| Phase | Original timing | Deferred | Combined direct |
|---|---:|---:|---:|
| Query | 69 | 54 | 63 |
| FFM including native work | 192 | 85 | 102 |
| Fetch outside nested hooks | 773 | 644 | 801 |
| Security field processing | 257 | 216 | 256 |
| Materialization | 308 | 287 | 354 |
| JVM allocated bytes per request, process probe | 343,581 | 292,922 | 305,861 |

Deferred batches copied 109,686 frame bytes onto the heap per page. The combined variant wrote 108,674 bytes and eliminated that copy. Hit materialization still allocated about 133 KB. The [raw probes](results/profiles) also cover planning, replay, serialization, Java transport, TLS, queue delays and observed array and segment copies. ID preparation and segment resolution are included in the enclosing hooks. FFM elapsed time includes callee work. There is no isolated empty-transition estimate. [GC and native tracking](results/gc.csv) cover whole JVM recordings including both arms. NMT excludes allocations outside the JVM allocator. RSS includes mapped files.

[Native probe](results/native.csv) on a single-thread FFM page used medians of 1,000-page windows. Two unique chunks required three decompression units without lookahead and two with it. Actual decoded bytes fell from 169,913 to 165,772 per 107,570 stored bytes (1.58× to 1.54×). Header work fell from 0.79 to 0.57 µs. Decompression took 25.5 and 26.7 µs, inclusive decode 46.6 and 49.4 µs, frame sink 23.1 and 24.1 µs, handle lookup 0.19 and 0.25 µs. These nested clocked spans include measurement cost. [Async-profiler](results/samples.txt) found decompression on 730 of 6,875 CPU stacks, including 566 leaves in decompress_slice. The Security wrapper was on 2,849 stacks including its callees. Inclusive samples overlap. The perf CLI was absent, perf_event_paranoid was 2.

## Reproduction

Use a disposable Linux checkout pinned to `3f1023cb1` for this earlier experiment. The [plugin follow-up](plugin/README.md#reproduce) uses the later checkout and shares only the initial staging steps. Build the distribution with `scripts/opensearch-dist.sh` and an empty release target with `cargo build --locked --release -j 3 -p lucene-ffi --no-default-features --features crypto,mimalloc`. Keep JDK 21 for Gradle. Use the bundled JDK for the benchmark. The staging script expects stock under `$NODE_HOME/stock` on the same filesystem and the shared jars under the checkout's target. The harness uses a test-only plugin jar without optional ML libraries or data packs. Do not deploy these installations. Keep the generated keys, environment and data private.

```bash
mkdir /tmp/hot
ln -s "$PWD" /tmp/hot/repo
cd /tmp/hot
B=repo/benchmarks/native-node/layers/cloud
bash "$B/stage.sh"
source "$B/environment.sh"
bash prepare-layers.sh
python3 sensitivity.py --compile-only
python3 parity.py original
python3 screen.py --out original --modes sequential ffm engine stock enhanced --forks 2 --ms 1000 --warm 2500
python3 cloud_report.py original/*.csv
python3 confirm.py --out https-original --variants base
python3 paired_report.py https-original/*.csv
bash "$B/build-variants.sh"
python3 parity.py combined heap base
python3 check_fetch.py combined base
taskset -c 0-2 python3 matrix.py --out micro.csv --variants base compact block hint plan direct view adaptive lazy combined heap --ms 500 --forks 2
taskset -c 0-2 python3 matrix.py --out grid.csv --grid --variants base d{32,64,128,256}k{64,128,256,512} --ms 500 --forks 2
python3 cloud_report.py micro.csv
python3 cloud_report.py grid.csv
python3 screen.py --profile --out profiles --variants early base combined heap --forks 1 --routes node https --clients 8 --ms 2000 --warm 3000
python3 profile_report.py profiles/*.jsonl
python3 gc.py profiles/*.jfr
python3 stacks.py base
bash "$B/native-profile.sh"
python3 native_report.py native-{base,block}.log
python3 cluster.py combined
cp replica-proof.json combined-cluster.json
python3 confirm.py --out node --variants early base combined --route node --clients 64 --pairs 2 --forks 2 --warm 20000 --ms 5000
python3 paired_report.py node/*.csv
bash "$B/candidate.sh"
python3 check_fetch.py candidate
python3 isolate.py --out isolate
python3 isolate_report.py isolate/*.csv
python3 parity.py original
python3 confirm.py --out https-candidate --variants base
python3 paired_report.py https-candidate/*.csv
python3 confirm.py --out long --variants base --route https --clients 32 --pairs 5 --forks 2 --warm 60000 --ms 120000
python3 paired_report.py long/*.csv
python3 long_report.py long/*.csv
python3 cluster.py base
```

Set ASPROF to the async-profiler executable (4.2.1 here). The stack run produces both collapsed stacks and a local HTML flame graph. The two experimental builds temporarily patch the Rust sources and restore them at exit. Use a clean checkout, never run builds together, and rebuild before reusing target/release. The experimental Java tree comes from the archived base commit. The final candidate uses the original native library. In the original and candidate sessions `base` selects no experimental flags and `parity.py original` selects the installed jar without probes. In the prototype JVMs `early` reproduces the listener timing and `base` enables late planning. Neither prototype is the exact baseline binary.

The micro screen samples all axis values across seven cases, with 500 ms of timed warmup and 500 ms per cell plus the worker warmup. Use `--full` to cross every axis. The 15 synthetic fixtures have 2,048 documents each. Hits are visited in doc order after planning. Reordered response validation runs separately in OpenSearch. [Secured checks](results/secured.jsonl) cover 48 sorted combinations per prototype, including match-all, term, range, Boolean, 1–1,000 hits, full, disabled and filtered source. These are parity checks, not throughput samples.

Reported rates use timed completions. Each worker also runs for 600 ms before the start barrier. Server CPU uses the entire sampling window divided by completions including warmup. External client CPU is separate. The CSVs include mean and percentile latencies or their raw nanosecond fields (mean is sum_ns / calls), RSS high-water marks and cgroup throttle deltas where available. Paired ratios are geometric means. Descriptive 95% intervals use 10,000 paired bootstrap draws across forks for screens and across pairs sharing one JVM for confirmations. Two forks give little information about host variance. No outliers were removed.

## Cloud envelope and limitations

* KVM guest reporting AMD EPYC 9V45 96-Core Processor. Five visible logical CPUs (0–4), cgroup v2 cpu.max 400000/100000, 16 GiB memory, no swap. Server and standalone processes pinned to 0–2, wire client to 3. No verified physical isolation. Initial load average 0.11 / 0.08 / 0.03, rising to 13.02 / 10.22 / 7.05 during load. No CPU pressure file available to separate host contention from the workers. Seven of 120 original measurement windows recorded cgroup throttling, 354,570 µs in aggregate. The 32 GiB overlay initially had approximately 30 GiB free.
* Rust 1.97.1 (8bab26f4f), x86-64-v3, release flags above. OpenSearch 3.9.0 (4ee42a94e87), bundled Lucene 10.5.1 and Temurin 25.0.4.1+1. Node heap 2 GiB, ActiveProcessorCount 6, container support off. External client heap 1 GiB, active processors 2. Standalone JVM heap 1 GiB, active processors 6. Same application flags as the [layer fixture](../README.md), fewer available CPUs. Request and query caches disabled.
* The original local snapshot was unavailable. The cloud fixture rebuilt the deterministic data, producing 67,246,215 bytes with different segment hashes. Every cloud single-shard node started from a stopped clone of the same seed. The runner checks [SHA-256](results/segments.json) on the three Lucene segment files before and after, excluding commit generations and node metadata. Distributed and synthetic data are separate.
* The experimental [clean NodeClient runs](results/node-summary.csv) gave 0.995× and 0.918× for early planning, 0.999× and 0.977× for deferred, 1.118× and 0.994× for combined, each versus Java fetch in its own JVM. Count controls moved from 0.64× to 1.48× in opposite orders, consistent with cold count code. No case justifies shipping a larger buffer on these numbers.
* In the deferred HTTPS profile the transport hooks recorded 411 µs CPU per request, TLS 64 µs, security 133 µs and the narrow serialization hooks 2.4 µs. The latter do not cover all JSON work. No changes were made to core networking, TLS or response delivery.

## Next experiments

1. Split query translation, native reader acquisition, security policy preparation and collector work using the same four query/fetch arms. Warm the count control independently. Run long confirmations on an isolated host before considering an isolated PR.
2. Test SIMD LZ4 match copying and a specialized small-block decoder against Java fixtures and real compression ratios. Count actual expanded bytes. The present two-chunk page has little avoidable expansion from repeated reads.
3. Investigate response-owned buffers only with an explicit release callback covering cancellation, retries, partial writes and slow clients. The synchronous visitor cannot give a retained SearchHit a safe lease on reusable scratch. Direct consumption removes one copy while Java still has to own the source.
4. Keep JSON projection, masking and SearchHit construction with OpenSearch until a supported hook can preserve duplicate keys, field order, source filtering, metadata, derived source and policy semantics. ID-only reads are the most promising narrower target for selective decoding. Do not substitute unfiltered source or return a borrowed slice from a closed arena.

## Validation and handoff

The [candidate security run](results/candidate-parity.txt) used the freshly compiled candidate and original native library. The label original means no prototype properties. The standard engine test compares hits across Java, native and Java again for the administrator, DLS only, FLS only, masking only and all three together. It also exercises denied access, eight concurrent workers, multiple flushes, reverse order, filtered or disabled source, and documents crossing 64 KiB and 1 MiB. These policies were tested for correctness. Single-shard throughput runs use the same unrestricted read-only role throughout. The sorted probes also forced a 32 KiB request breaker and verified recovery for the experimental base and combined builds.

[Distributed checks](results/candidate-cluster.json) used three secured nodes, four primaries and a replica each. The [paced HTTPS windows](results/candidate-paced.jsonl) use a reader subject to DLS, FLS and masking and include slow readers and exact native counters. They are short backpressure checks with cold starts. The admin partial request returned the expected 256 ordered hits from four successful shards with one failed shard. Strict admin execution rejected the same request. Three task cancellations and three disconnects observed active native cancellations and returned tracked resources to baseline in 82–173 ms. Replica retry took 678 ms after the injected node loss and the cluster recovered to green. The first prototype cancellation attempt raced a completed task. The TLS fixture now keeps a wider aggregation in flight so task polling can observe it. This tests cancellation of a live distributed search, without establishing which instruction was executing when it was interrupted.

[Candidate sorted search checks](results/candidate-sorted.jsonl) replayed all 13,320 multi-hit documents from batches. Only the 12 single-hit cases used single reads. The request breaker rejected a 100-hit request at 32 KiB and the same search succeeded after restoration.

The prototype passed 11 native fetch tests including repeated and reordered IDs on a Java fixture. The final plugin passed 11 focused JVM tests and the complete Gradle check with default analysis features and mimalloc (102 JUnit tests, 13,078 writer checks and 374 encrypted store checks). The benchmark-only library initially failed the Japanese tokenizer test because the performance build disables optional analysis features. Use a normal release build for validation. The node's older Lucene skips newer-version fixtures inside the self-test.

The native gate passed through rustdoc, including both Clippy targets after provisioning the ARM64 cross C compiler for zstd-sys. Workspace coverage could not finish on the 32 GiB overlay. The build was interrupted at 291 executables and 15 GiB of coverage artifacts with only 3.1 GiB left. After clearing the incomplete coverage target, focused lucene-ffi coverage passed 285 tests with seven ignored and covered all 143 lines in jvm_fetch.rs. Its crate-wide line total was 74%, failing the focused 95% check. The workspace total remains unknown. The remaining gate commands passed separately (2,012 release search tests with two ignored, 122 data-pack tests). Tier 2 review found no production callback defect. Its reporting corrections include the process rows, within-fill lookahead, policy scope and per-window batch counters for the long run.
