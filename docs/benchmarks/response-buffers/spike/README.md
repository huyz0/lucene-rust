# Fetch and response buffer spike

Secured OpenSearch 3.9 fork at c6a3b87f with lucene-rust 366d49be0. Each synthetic index has one primary shard and one searchable segment of 5,000,000 live documents. Top ten hits include source. Full text uses a single term from 1,024 terms, with 48 tokens per document. Vector uses 128-dimensional L2 extended HNSW with k = 10. The baseline uses the accelerated fork with all four switches off. [Earlier stock comparisons](../comparison.md) use separate runs.

## Mean time per request in microseconds

Native spans include the FFM transition and the work done in Rust. Other server time includes Java, waits and probe overhead. Server timing ends at the REST handoff, before asynchronous writes finish. Client timing includes the loopback HTTPS round trip. p95 is the client percentile. Columns overlap.

| Workload | Cumulative change | Native | Other server | Server | Client | Client p95 | Downcalls | FFM copies |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Full text | Fork baseline | 110.6 | 229.0 | 339.7 | 565.3 | 718.7 | 25 | 15 |
| Full text | Batch + inline | 105.4 | 239.3 | 344.7 | 569.2 | 747.4 | 7 | 8 |
| Full text | Add direct response | 108.3 | 239.4 | 347.8 | 588.2 | 752.9 | 7 | 7 |
| Full text | Add direct socket | 119.7 | 277.3 | 397.0 | 650.6 | 895.1 | 7 | 7 |
| Vector | Fork baseline | 591.1 | 368.3 | 959.4 | 1234.3 | 1427.2 | 29 | 10 |
| Vector | Batch + inline | 597.3 | 424.0 | 1021.3 | 1294.9 | 1595.7 | 9 | 10 |
| Vector | Add direct response | 566.4 | 404.5 | 971.0 | 1238.5 | 1435.8 | 9 | 9 |
| Vector | Add direct socket | 602.0 | 425.2 | 1027.1 | 1314.0 | 1671.3 | 9 | 9 |

Each JVM warmed on 18,432 mixed requests per workload. Four measured blocks of 1,024 source-on requests alternate with source-off blocks. One persistent HTTPS connection per workload, admin identity, request cache disabled. Runs were sequential, from all changes enabled back to baseline. Each configuration gets one JVM. JIT, GC, CPU scheduling and probe overhead limit the precision of small latency differences. Counts exclude periodic statistics. Copies count instrumented MemorySegment.copy operations, including query inputs and IDs. They exclude other array copies, native decoding, JSON, Netty and TLS. The downcall totals include the vector last-error setter. Counters showed no increase in accelerated query errors or search fallbacks. A document can still use the ordinary reader.

## What changed

1. Set `-Daccelerated.spike.batch=true -Daccelerated.spike.inline=true` to fetch eligible local hits in document order through the authorized reader, then restore rank. The new local path supports 2–256 hits with no source filters. A frame holds up to 32 documents or 64 KiB. Heap slices refer to retired arrays. Inline derived source avoids ten vector reconstruction downcalls and ten releases on this workload. The existing vector path already batched the initial stored fields.
2. Add `-Daccelerated.spike.direct=true` to let Rust fill a JVM-owned direct buffer during the call. Eligible source slices travel through the visitor and SearchHit to JSON output. A composite interleaves those views with copied metadata. No Rust allocation is lent beyond the call. Direct allocations use GC-managed lifetimes with separate reservation limits of 128 MiB for batches and 16 MiB for framing. Cap exhaustion falls back to copying. Frames too large for the selected capacity can fall back to individual reads. These caps do not bound Netty or total process memory.
3. Add `-Daccelerated.spike.socket=true` to try pooled direct HTTP reads and a single-direct-buffer socket write. The direct receive path carries encrypted data. Security, Java parsing, rewriting and query construction still precede Rust. The execution inputs have a different layout from REST JSON, so no raw Netty request was passed to Rust. JDK TLS used heap output and all measured HTTPS writes still staged. No TLS provider changes were attempted.

Both direct configurations composed one response and recorded one retain and one release per request on average. This confirms the Netty handoff. The probes do not track every copy inside the encoder or TLS. All switches default off.

## Reproduction

The two patches apply to the commits above. The evidence archive includes source-on and source-off timings, segment info, correctness checks and the harness for the existing instrumented workspace. It omits binaries, certificates, credentials and index data. Run `python3 spike/summarize.py control3 heap3 buffers3 full3` from the extracted directory for the CSV. To repeat the live experiment use a disposable copy of the prepared node, the matching release FFI library, the saved original jars, and the existing probe setup. Run spike/build.sh with the node stopped, then spike/pair.sh full3 buffers3 heap3 control3. Security loads its own copies of both Netty jars. Keep them aligned with the fork. The scripts target this workspace and are unsuitable for a live cluster.

## Checks and decision

Keep all four switches off for this workload. Mean client latency increased by 0.7% for text and 4.9% for vector with batching and inline source. With direct responses it increased by 4.1% and 0.3% relative to baseline. With direct sockets too it increased by 15.1% and 6.5%. These are observations from one comparison. An earlier exploratory build with different buffer handling and mixed transport jars showed a small gain for heap batching on full text. The gain did not reproduce. The mean time inside the explicit FFM copies at baseline was 1.25 µs for text and 1.04 µs for vector. Larger sources and more concurrent clients could change the tradeoff.

- All variants matched 200 parsed responses captured from the original node, ignoring took and phase_took. Included paging, source filtering, disabled source, pretty output, filter_path, IDs, scores and rank.
- A separate mixed-size fixture covered 8 to 69,000 bytes of padding, document restrictions, field exclusion and masking. Restricted term and kNN returned 10 and 6 hits respectively. The test checked authorization and content of returned hits. It did not establish kNN recall.
- An early run with the Security plugin's old private transport jar yielded 94 retains and 88 releases. After deploying both matching fork jars, 120 connections across six workers with 40 early closes produced 101 composites, 101 retains and 101 releases. All 80 completed responses matched the expected hits. This is a finite stress check and does not establish leak freedom.
- Changed Java sources compiled with the fork. Stock 3.9 API compilation and class-loading smoke checks passed with optional hooks unavailable. Stock was not benchmarked again.
- Changes remain local on spike/response-buffers in both repositories. The disposable benchmark node was stopped and its original binaries restored.
- Three focused Rust fetch tests passed. The full Docker suite requires at least 25 GiB free on the Docker drive. The workspace currently has 18 GiB free. See [preflight output](preflight.txt).
