# Plugin costs after restoring native batches

This follow-up starts at [3f1023cb1](https://github.com/huyz0/lucene-rust/commit/3f1023cb151d5b08a0be7c291e9215b0cb81fc7d). That revision already batches the secured standard engine. The question here is how much work the plugin can remove while replaying hits through OpenSearch.

## Five independent changes

| Arm | Change | Semantic boundary |
|---|---|---|
| visitor | Validate a two-binary-field frame by absolute offsets before the first visitor call. Avoid constructing deferred loaders on that path. | Keep field order, needsField, NO, STOP, streaming callbacks and exceptions. Unrecognized frames enter generic replay at the original position. |
| hit | For exactly OpenSearch FieldsVisitor, supply a private byte array directly to its binary callback. | Lucene's default streaming overload does the same allocation and dispatch. Every subclass and wrapper still gets the streaming call. SearchHit construction stays in OpenSearch. |
| query | Reuse the encoding of the exact rewritten MatchAllDocsQuery class and clone its bytes per request. | No shared query results or reader state. Preserve DFS prefixes, eligibility, reader acquisition and cancellation. Fall back to the full encoder for min_score, post_filter or any other class. |
| ids | With source explicitly disabled, ask the native batch encoder to defer strings and binaries from 128 bytes. | Keep field number, type, length and ordinal. The actual visitor can still request the value. The optional symbol falls back to standard frames with an older library. |
| owned | Use Java-owned confined output for a fetch and copy directly into a private array per requested binary for the stock visitor. | Each retained source has its own array. The arena is breaker-accounted at the existing batch capacity and closed at fetch end. Custom visitors still receive synchronous inputs. |
| all | Enable all five changes. | The owned path includes the array dispatch required for direct buffers. Effects overlap. |

A visitor can choose a different source field name, so even the ID is unsafe to lend from mutable batch scratch. An array shared across hits could expose adjacent values or outlive the reader. The owned path avoids both cases. There is no core modification, new transport or reader unwrapping for hit delivery. No attempt is made to override the Security visitor or build SearchHit objects independently of OpenSearch.

## Separate profiling runs

[Agent data](results/phases.csv) uses eight concurrent NodeClient workers, one fresh JVM per arm and 2.5 s measurement windows after 4 s warmup per shape. The agent observes method entries, exclusive worker CPU, allocation requests and selected copies. Instrumentation overhead varies with call count. In particular, the prototype has extra visitor hooks. Compare clean timings separately.

* Match-all translation fell from 10 observed calls and 240 allocated bytes per full page to five calls and 16 bytes. This is a small fraction of total allocation. The zero-hit match-all control repeats this comparison without fetching.
* On full pages the visitor probe ran 100 times, with 200 binary deliveries. The hit arm gave the exact visitor 200 owned arrays. The owned arm shows 118,216 allocated bytes inside that dispatch. Both retain the cost of representing the source in Java.
* With source disabled, copies observed by the fetch hooks fell from 110,086 to 3,716 bytes per page. This is the native frame transfer plus document IDs. The deferred path still decodes enough of the stored block to find each field.
* With owned output the fetch hooks observed 400 segment-copy bytes per page, the input IDs. A ByteBuffer get into the owned array is still a copy. These numbers measure only transfers the hooks see. They exclude other allocations and later serialization.
* The stock full-page JVM allocated about 371 KB per request and the prior plugin about 253 KB. ID-only was 240 KB and 142 KB respectively. These process totals include background allocation during short windows. A reduction in allocated bytes alone cannot predict throughput.

## Measurement

The cloud guest retained the prior [sealed segment manifest](../results/segments.json). The fixture asserts SHA-256 equality for every clone on launch and shutdown. Data, JDK, server heap, active processor count and release flags follow the [cloud baseline](../README.md). Five virtual CPUs are visible on a four-CPU quota with 16 GiB of memory. Affinity is 0–2 for the server and 3 for the external wire client. There is no verified physical isolation. Only one node session runs at a time. Each stock node has OpenSearch Security and the disposable benchmark endpoint. The standard indexing engine and authenticated reader are common to all arms.

The clean comparison uses 32 clients, two fresh JVMs per arm, one seeded arm order and its reverse. Each JVM warms for ten seconds per cell, 60 seconds total. It measures two five-second windows per cell in opposite order. An additional 600 ms worker warmup precedes each barrier. NodeClient requests include 100 full hits, 100 IDs with source disabled, size-zero match-all and the existing Boolean filter count. HTTPS and TLS gRPC measure full pages. Every accelerated page must record exactly 100 batch reads per request, including worker warmup, with zero accelerated errors. Every count must fetch zero documents. The plugin variants share an experimental binary. The previous plugin uses its original library.

Throughput uses timed completions. Server CPU per request includes the worker warmup and excludes the separate wire process. RSS high-water marks are cumulative in a JVM. Ratios are geometric means of matched window ratios by fork and repetition. The min and max columns give the two fork ratios. Two forks cannot estimate host variance reliably. No outliers are removed.

## Screening results

[Clean windows](results/clean) and [summary including latency, CPU and memory](results/comparison.csv). All throughput columns except the last compare with stock. The last compares NodeClient full pages to the prior plugin.

| Arm | Page | IDs | Match-all count | Boolean count | HTTPS page | gRPC page | Page vs prior |
|---|---:|---:|---:|---:|---:|---:|---:|
| Stock | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.087 |
| Prior | 0.920 | 0.955 | 0.978 | 0.648 | 1.008 | 0.873 | 1.000 |
| Visitor | 0.849 | 0.879 | 0.935 | 0.617 | 1.000 | 0.879 | 0.922 |
| Hit | 0.946 | 0.903 | 0.959 | 0.647 | 0.887 | 0.845 | 1.028 |
| Query | 0.935 | 0.919 | 0.987 | 0.642 | 1.016 | 0.918 | 1.016 |
| IDs | 0.873 | 0.880 | 0.947 | 0.589 | 0.991 | 0.891 | 0.949 |
| Owned | 0.904 | 0.901 | 0.945 | 0.657 | 1.103 | 0.924 | 0.982 |
| All | 0.843 | 0.901 | 0.924 | 0.642 | 0.902 | 0.810 | 0.916 |

The combined build lost to the prior plugin in both NodeClient page blocks. The simpler visitor check added work before the same callbacks. The owned buffer showed a promising HTTPS result but the two ratios versus prior were 1.003 and 1.196. NodeClient page CPU rose 3.1%. The ID-only arm saved transfers but lost 7.9% on ID throughput. Even controls moved between binaries. A disabled feature in the prototype still shares changes to code layout and dispatch. The screen measures the cost of those builds together with their enabled features.

The Boolean count has no document reads. On that shape the prior plugin's two downcalls together cost 166.7 µs of worker CPU per request including native execution. Reader work cost 18.6 µs and translation 18.0 µs with 2,312 allocated bytes. Stock's instrumented query phase cost 149.6 µs. The scopes differ and the probe adds work per method. These data point to the query path as a separate problem. Caching a match-all encoding cannot improve the Boolean filter. The next comparison should isolate native filter execution, scorer setup and cache state on identical queries before changing more visitor code.

## Reproduce

Follow [cloud setup](../README.md) through `bash prepare-layers.sh` using the current checkout. The build regenerates the original library in `original.so`. Use a disposable clean checkout since the build temporarily restores the three prior Rust files and then restores the current code. The [patch](experiment.patch) includes tests and is based on 3f1023cb1. Use the bundled JDK 25 for the Java builds and JDK 21 for Gradle dependencies.

```bash
P=repo/benchmarks/native-node/layers/cloud/plugin
bash "$P/setup.sh"
bash "$P/build.sh"
python3 compare.py --out probe --profile --clients 8 --forks 1 --warm 4000 --ms 2500 --reps 1
python3 report.py probe phases.csv --profile
python3 compare.py --out clean --clients 32 --warm 10000 --wire https grpc
python3 report.py clean comparison.csv
python3 security.py
python3 security.py --cluster --arms all
python3 compare.py --large --out big --arms stock before ids --clients 32 --warm 14000 --ms 10000
python3 report.py big big.csv
```

## Large stored values

[Large fixture manifest](results/large-segments.json), [raw windows](results/big) and [summary](results/big.csv). The first 100 documents have 16 KiB payloads. The other 65,436 have 1 KiB. The run checks all 100 payload lengths before timing source-disabled match-all pages. It warms each of two shapes for 14 s and measures twice for 10 s per shape per JVM, using two JVMs per arm. Each arm reads a clone of this second sealed index.

| Arm | Median pages/s | vs stock | CPU ms/page | p95 ms | p99 ms | Batched hits/page |
|---|---:|---:|---:|---:|---:|---:|
| Stock | 1,769 | 1.000 | 1.704 | 26.54 | 31.30 | n/a |
| Prior | 3,433 | 1.926 | 0.881 | 15.48 | 19.35 | 99 |
| IDs | 3,715 | 2.049 | 0.807 | 14.85 | 18.88 | 100 |

Most of the advantage over stock already exists on the prior plugin. Deferring the payload improved throughput over that plugin by 3.1% and 9.9% across forks, with a paired geometric mean of 6.4%. Server CPU dropped 6.3%. The match-all count moved by +1.4%. With three full documents per 64 KiB buffer the prior path left one singleton. Deferral avoids transferring the unwanted value and can fill by document count. This comparison cannot separate the effects of fewer copies and fewer calls.

The follow-up adaptive variant starts with ordinary reads and turns on deferral only after a source-disabled batch returns fewer complete frames than requested. When 33 hits remain it requests 31 so that the final call can serve two. The optional symbol and the ability to load any value requested by the visitor remain essential.

```bash
python3 compare.py --out selected --arms stock before selected --warm 10000 --ms 7000 --wire https grpc
python3 report.py selected selected.csv
python3 security.py --arms selected
python3 check_fetch.py candidate
python3 security.py --cluster --arms selected
bash "$P/adaptive.sh"
python3 compare.py --ids-only --out adapt1 --arms stock before adaptive --warm 10000 --ms 7000
python3 compare.py --large --out adapt16 --arms stock before adaptive --warm 10000 --ms 7000
python3 report.py adapt1 adapt1.csv
python3 report.py adapt16 adapt16.csv
python3 security.py --arms adaptive
```

## What survived the second pass

Each row below uses separate fresh trials with stock and prior controls inside that trial. Ratios across rows are unsuitable for division. The first trial uses 10 s warmups and 7 s measurements per cell. The second uses 10 s and 5 s. Both adaptive trials use 10 s and 7 s. There are two measurement passes in each of two JVMs per arm. The first stock warmup block of the encoding trial overlapped format and parity checks. All clean measurement windows ran without other builds or probes.

| Trial | Shape | vs stock | vs prior | CPU vs prior | Prior-relative range between forks |
|---|---|---:|---:|---:|---:|
| [Hit + query](results/selected.csv) | NodeClient full | 0.898 | 1.053 | 0.948 | 0.977–1.136 |
| Hit + query | HTTPS full | 0.826 | 0.946 | 1.099 | 0.937–0.955 |
| Hit + query | gRPC full | 0.863 | 0.870 | 1.104 | 0.836–0.906 |
| [Query alone](results/encoding.csv) | NodeClient full | 0.898 | 0.979 | 1.021 | 0.957–1.002 |
| Query alone | HTTPS full | 1.103 | 1.015 | 0.950 | 0.953–1.080 |
| Query alone | gRPC full | 0.926 | 1.032 | 0.950 | 1.004–1.061 |
| [Adaptive](results/adapt1.csv) | NodeClient IDs, 1 KiB | 0.870 | 0.981 | 1.016 | 0.863–1.116 |
| [Adaptive](results/adapt16.csv) | NodeClient IDs, 16 KiB | 2.038 | 1.076 | 0.928 | 1.062–1.090 |

The hit + query trial used the exact-class array callback with a bounds check and no experiment switches. Both wire routes lost in both blocks. Match-all encoding alone saves 224 bytes but did not reproduce the initial page improvement. Stock HTTPS fell to 1,713 pages/s in one encoding window. Both changes remain as patches only. The adaptive experiment uses the prior Java plugin with only the source-disabled hint enabled and the new native library. The large-value arm improved in both forks. Its count-only control gained 1.4%. The small-value arm has high variability and does not establish a benefit.

```bash
python3 compare.py --out encoding --arms stock before encoding --warm 10000 --ms 5000 --wire https grpc
python3 report.py encoding encoding.csv
python3 security.py --arms encoding
python3 check_fetch.py candidate
python3 security.py --cluster --arms encoding
python3 security.py --arms final
python3 check_fetch.py candidate
python3 compare.py --large --out finalprobe --profile --arms stock before final --clients 8 --warm 4000 --ms 2500 --forks 1 --reps 1
python3 report.py finalprobe finalphases.csv --profile
python3 compare.py --large --out finalbig --arms stock before final --warm 14000 --ms 10000
python3 report.py finalbig finalbig.csv
python3 security.py --cluster --arms final
python3 security.py --arms compat
```

## Final candidate

Only adaptive deferral is enabled. There is no new setting or protocol. The outer fetch marks an explicit source-disabled request after planning. A successful partial batch enables the optional lazy function for subsequent fills during that fetch. A completely empty frame still follows existing single-read fallback. Clearing the fetch clears both hints. Large or small, a value that a visitor requests is loaded by ordinal through the same breaker-accounted callback. The reader excludes `index.derived_source.enabled` from batching. k-NN vector reconstruction has a separate path. Security still sees the original fields and makes all acceptance, filtering and masking decisions.

[Final phase profile](results/finalphases.csv) on the large ID-only fixture, per page with eight clients. Calls include the non-fetch calls common to both plugin builds. CPU includes instrumentation and native execution. The agent attributes work to the innermost observed method.

| Measurement | Prior | Final |
|---|---:|---:|
| Panama calls | 38 | 8 |
| Segment-copy bytes charged to fetch hooks | 1,632,989 | 53,100 |
| Fetch CPU µs | 624 | 579 |
| Downcall CPU µs | 703 | 685 |
| Security field callbacks | 547 | 547 |
| Hit materialization CPU µs | 211 | 207 |
| Process allocated bytes | 149,799 | 151,118 |

The first three hits still carry their values. The remaining 97 fit into four more batches. The 96.7% reduction in tracked fetch transfers is specific to this shape. The profiler assigns the prior singleton's extra 16,453 bytes to materialization. Native calls still locate and decode stored fields. There is no evidence of lower process allocation in this profile. Stock recorded 2.37 MB in array copies within the security field hooks and 1.28 MB in segment copies there. That attribution includes work called through the wrapper. It cannot establish the cost of the policy itself.

[Final clean comparison](results/finalbig.csv) at 32 clients uses the same large index, 14 s warmups per shape and two 10 s windows per shape in each of two fresh JVMs per arm. The final jar has no experiment flags. Each document read came from a batch. Throughput and latency columns are medians of four windows. Relative results use the geometric mean of matched ratios.

| Arm | Pages/s | Mean ms | p50 ms | p95 ms | p99 ms | CPU ms | Median JVM high-water MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| Stock | 1,917 | 16.68 | 15.08 | 26.34 | 31.37 | 1.575 | 2,504 |
| Prior | 3,499 | 9.14 | 8.05 | 15.55 | 19.21 | 0.855 | 2,540 |
| Final | 3,597 | 8.88 | 7.67 | 15.20 | 19.25 | 0.841 | 2,532 |

The final page ratios were 1.875× stock and 1.038× prior, with 3.8% less paired CPU than prior. The two prior-relative fork ratios were 1.036 and 1.041. The CSV includes illustrative 95% t intervals on paired log throughput ratios with one degree of freedom. They assume independent normal block effects. With only two blocks this assumption cannot be checked. The final interval vs prior is 1.004–1.073 but the unaffected count control moved by +5.0%. The adaptive prototype's earlier interval spans 0.911–1.270. These intervals cannot quantify host drift or selection from several experiments.

Keep the change on the spike. Its narrower transfer is reproducible. The throughput effect is too uncertain for an isolated PR. The large-payload results apply only to 100 ID-only hits on NodeClient. They do not imply an improvement for ordinary full source or restricted users. Repeat with a same-JVM toggle, warmed controls, longer windows and mixed payloads on an isolated host. The [earlier cloud notes](../README.md#next-experiments) cover SIMD and decompression. The plugin has no demonstrated safe release hook for lending response buffers. Native materialization or projection would need a supported ownership contract and exact parity for filtering, masking and derived source.

## Validation

All five individual prototypes, all together, the two narrower binaries, adaptive and the final jar passed [secured parity](results/security.txt). The test checks admin, DLS, FLS, masking, combined restrictions and denied access, concurrent requests, two segments, reversed order, source disabled alongside stored fields, filtered source and a post-filter with minimum score. The encoding and final runs also interleave 16 KiB values among the existing 64 KiB and over-1-MiB cases.

The [final sorted checks](results/final-sorted.jsonl) covered 48 combinations of query, size and source mode, followed by a 32 KiB breaker refusal and successful retry after restoring the limit. The [four-shard TLS proof](results/final-cluster.json) verified cancellation, disconnect cleanup in the presence of active child tasks, replica promotion and retry after node loss. The cluster returned to green. The six cleanup times were 107–193 ms. Partial and strict failures were exercised separately. The [paced restricted reads](results/final-paced.jsonl) are backpressure checks. They request full source and do not measure lazy ID-only speed.

The final Gradle check passed 103 JUnit tests with no skips, 13,046 writer checks and 374 encrypted store checks. The earlier experimental build passed 12 focused FFI fetch tests. The Java test covers a retained source after batch reuse and close, requesting a deferred source despite the hint, a streaming-only override, NO and STOP. Tier 2 review identified a library staging path issue when the checkout is a symlink. The script now uses absolute destinations and checks the optional symbol. Inspection of the measured libraries confirmed the symbol only in the new library. All recorded large windows passed the stricter per-arm batch assertions.

The native repository gate passed preflight, both Clippy targets, formatting, benchmark checks, repository scripts and rustdoc. The 32 GiB overlay lacked room for workspace coverage. The build was stopped after about 340 executables and 16.6 GiB of generated artifacts. The workspace total remains unknown. A separate `scripts/coverage.sh -p lucene-ffi -- --fail-under-lines 95` run passed 287 tests with seven ignored. It covered 167 of 168 lines in jvm_fetch.rs (99.40%) but failed the focused crate threshold at 74.08%.

The remaining gate tests ran separately. Release search passed 2,012 tests with two ignored and the five analysis modules passed 122 tests over data packs. The compatibility run paired the final jar with the prior native library lacking the new symbol and passed the extended security parity checks using ordinary batches.
