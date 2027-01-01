# Avoiding per-request direct allocations

> Correction from the [allocator probe](../batch/run/batch/pool.txt) — the default allocator had zero direct arenas. Modes 5, 10 and 14 used Netty direct buffers without demonstrated pooling. Only the [dedicated arena experiment](../batch/README.md) verified pooling.

The secured OpenSearch 3.9 fork ran on loopback HTTPS with the Security plugin and matching fork Netty jars in both locations. The existing synthetic full-text and 128-dimensional vector indexes each contain one searchable segment of 5 million documents. All measured requests ask for source. This is a comparison against the accelerated fork's original fetch behavior in the same instrumented build. See [the earlier stock comparison](../comparison.md) for separate stock results.

## Mean HTTPS latency

Times in µs include one client, HTTPS and the network stack. Changes compare with mode 0. The last column measures JVM-wide heap allocation per top-100 request. It excludes direct and Rust allocation. The extra columns in [results.csv](results.csv) include mean server time through REST handoff, client p95, rounds won, counters per request and allocation in bytes.

| Mode | Full text 10 | Vector 10 | Full text 100 | Heap KiB at 100 |
|---|---:|---:|---:|---:|
| 0 · Original | 600 | 1,305 | 1,450 | 261.7 |
| 1 · Heap batch | 690 (+15.1%) | 1,367 (+4.7%) | 1,295 (-10.7%) | 246.4 |
| 2 · Fewer wrappers | 670 (+11.8%) | 1,373 (+5.2%) | 1,275 (-12.1%) | 236.0 |
| 3 · Heap slices | 682 (+13.6%) | 1,250 (-4.2%) | 1,257 (-13.3%) | 269.2 |
| 4 · Response pages | 702 (+17.1%) | 1,349 (+3.4%) | 1,243 (-14.3%) | 217.2 |
| 5 · Netty output | 687 (+14.6%) | 1,280 (-1.9%) | 1,257 (-13.3%) | 234.7 |
| 6 · Custom output | 714 (+19.1%) | 1,222 (-6.4%) | 1,261 (-13.1%) | 232.1 |
| 7 · Critical batch | 705 (+17.5%) | 1,286 (-1.5%) | 1,224 (-15.6%) | 216.6 |
| 8 · Adaptive | 687 (+14.5%) | 1,240 (-5.0%) | 1,314 (-9.4%) | 216.0 |
| 9 · Fresh direct | 740 (+23.4%) | 1,363 (+4.4%) | 1,543 (+6.4%) | 315.7 |
| 10 · Netty fetch | 677 (+12.9%) | 1,392 (+6.6%) | 1,378 (-5.0%) | 300.2 |
| 11 · Custom fetch | 690 (+15.1%) | 1,285 (-1.6%) | 1,420 (-2.1%) | 290.9 |
| 12 · Direct to page | 697 (+16.2%) | 1,427 (+9.3%) | 1,293 (-10.8%) | 261.5 |
| 13 · Heap to page | 697 (+16.3%) | 1,367 (+4.7%) | 1,268 (-12.6%) | 244.8 |
| 14 · Netty scratch | 667 (+11.2%) | 1,288 (-1.3%) | 1,243 (-14.3%) | 217.9 |

## Mechanisms

| Mode | What actually ran |
|---|---|
| 0 | Original fetch behavior, including the vector path's existing batch with deferred source. |
| 1 | Reused FFI scratch, a bulk copy to a retired heap array per batch and inline derived source. |
| 2 | Added direct offsets into the heap array for IDs and source on the local text path, avoiding a ByteBuffer slice and ID replay copy. |
| 3 | Interleaved small, stable heap source slices with JSON framing. Only eligible raw JSON uses this path. |
| 4 | Copied those slices straight into the existing OpenSearch BytesStreamOutput pages at serialization, avoiding composite parts and extra direct allocation. |
| 5 | Packed the mode 3 response into one Netty default direct buffer at HTTP handoff, up to 64 KiB. Netty owns the resulting buffer. |
| 6 | Used a bounded cache of up to 64 direct slots of 64 KiB instead, returning them when Netty deallocates the wrapper. |
| 7 | Mode 4 with a bounded critical FFM call into Rust replacing the single MemorySegment.copy per frame. |
| 8 | Used pages for sources below 1 KiB and retained larger slices. This threshold is an experimental choice. |
| 9 | Earlier direct-buffer design with fresh direct fetch buffers and direct JSON framing. |
| 10 | Rust filled a Netty default buffer. Direct source slices and pooled JSON metadata reached Netty as a composite. |
| 11 | Same design using custom power-of-two bins, up to 64 cached buffers per size. |
| 12 | Rust filled pooled direct batches. A bounded Rust call then copied each eligible source directly into an existing OpenSearch heap page. |
| 13 | Rust copied from a retired heap batch to existing response pages through critical FFM. |
| 14 | Rust filled Netty default scratch. Copied once to the retired heap array, immediately released scratch and used the page writer. |

Modes 10–12 use automatic foreign-memory arenas so exposed buffers cannot be recycled before the last view dies. They still incur lifetime tracking. A 128 MiB reservation cap falls back to copying. A borrow is counted separately from a new allocation. The custom cache counts misses. The Netty allocator may allocate on a miss and its actual native allocation count was not measured. Modes 5 and 6 only change the final handoff. They keep the heap fetch copy. Mode 14 has no cross-request ownership after the synchronous copy.

The critical Rust routine only copies a validated span, at most 64 KiB for a batch and one page fragment for direct placement. It performs no search, decompression, I/O, allocation or callbacks while Java arrays are pinned. No test pins Java heap memory across an unrestricted fetch. Direct placement here is a final copy into a page. The authorized visitor and SearchHit still precede serialization. Eliminating the intermediate representation entirely would require deferring the authorized fetch or changing the response contract.

## Repeatability

- fts top 10, mode 4 versus mode 0. First pass -6.7%, final pass +17.1%. Final heap change -4.3%.
- vec top 10, mode 4 versus mode 0. First pass +4.2%, final pass +3.4%. Final heap change -4.5%.
- fts top 100, mode 4 versus mode 0. First pass -10.4%, final pass -14.3%. Final heap change -17.0%.

The preliminary pass used ten modes. It uncovered an additional 1 KiB eligibility threshold on heap-backed FieldsVisitor values, so the vector page and raw-slice modes in that pass did not actually take those paths. The final build relaxed that threshold only for the experiment. Use the final pass for vector conclusions. All 180 preliminary blocks were saved before a dictionary subtraction failed in the end-of-run statistics printout. The final pass fixed that reporting bug.

The final pass rotated 15 modes in one JVM, in three random permutations each followed by its reverse. Each mode warmed on 1,152 top-10 requests per workload or 192 top-100 requests. Six measured blocks per mode used 384 or 128 requests each, after eight unmeasured requests per block. Request caching was off. System activity, JIT, GC, probe costs and shared cache state can move the results. The modes carry different numbers of timing probes. Allocation estimates use differences in ThreadMXBean total allocated bytes divided by the block size, including background threads and boundary requests. These data do not isolate the cost of memory management.

## Allocation and ownership checks

The 5M top-100 full-text results were most consistent on the heap path. Mode 4 won all six paired rounds in both passes. The critical-copy mode was faster in the final mean, but the measured copy spans differed by less than a microsecond per request (1.90 µs in mode 4, including the ID copies, versus 1.10 µs inside the critical calls alone). This does not establish that the critical calls caused the timing difference.

For top-10 text the custom fetch cache (mode 11) allocated 1.90 new direct buffers per request for two loans. The output-only custom pool (mode 6) recorded zero misses in those measured blocks. Its asynchronous handoff still packs a copy. For top-100 text, the shared 128 MiB outstanding reservation limit was reached in modes 10, 11 and 12. Their latency reflects a mix of pooled and fallback paths. Mode 10 composed 0.67 direct responses per request and mode 11 composed 0.46. The server-wide shared cap and GC cadence affect comparisons between modes.

A separate check started each direct variant after explicit GC, fetched 256 top-100 responses and compared every hit with the baseline. The final GC was outside the timed benchmark.

| Mode | Borrows | Reclaimed during check | New custom slots | Reservation refusals | Reclaimed by final GC |
|---|---:|---:|---:|---:|---:|
| 10 | 1280 | 0 | 0 | 0 | 1280 |
| 11 | 1280 | 0 | 1088 | 0 | 1280 |
| 12 | 1024 | 0 | 0 | 0 | 1024 |

## Larger sources on a separate fixture

Each synthetic index held 128 documents with random text padding. The measurements use single-client top 10, 288 requests per mode and payload size. The client checks every set of hits against mode 0. These are small-index exploratory tests. An oversized batch can return a short prefix or fall back to a per-document read, particularly with the 16 KiB minimum direct buffer. Do not extrapolate these times to 5M documents.

| Mode | 4 KiB padding per hit | 16 KiB padding per hit |
|---|---:|---:|
| Original | 870 µs | 1,115 µs |
| Heap batch | 946 µs | 1,117 µs |
| Heap slices | 837 µs | 878 µs |
| Response pages | 876 µs | 989 µs |
| Critical batch | 856 µs | 1,004 µs |
| Adaptive | 859 µs | 952 µs |
| Fresh direct | 982 µs | 988 µs |
| Netty fetch | 978 µs | 1,018 µs |
| Direct to page | 929 µs | 1,074 µs |
| Heap to page | 832 µs | 979 µs |
| Netty scratch | 825 µs | 1,024 µs |

## Validation and reproduction

- Each mode passed 200 saved semantic comparisons including source filtering, paging, pretty output and filter_path. The final main run recorded 120,240 accelerated requests including warmups and no accelerated search errors or query fallbacks. Per-document or buffer fallbacks are separate.
- Modes 4, 5, 6, 7 and 10 through 14 were also checked with a mixed-size fixture, document-level restrictions, field exclusions and masking, then 120 loopback connections per mode including 40 early disconnects. The 80 normal responses in each test matched expected hits. These are finite checks, not proof of leak freedom or production readiness.
- See [all variants](results.csv) for measured timings and counters.
- The [plugin overlay](plugin-bench.patch) and [OpenSearch overlay](opensearch-bench.patch) are benchmark-only diffs above [the earlier spike](../spike/README.md). They depend on the prepared node's timing probes, mapped counter file and benchmark paths. No original checkout files were changed in this round. The original binaries were restored after testing. The harness omits jars, credentials and the index data.
- To repeat on an equivalent disposable setup, start with the earlier spike and its instrumented node. From /workspace/run compile `rustc +1.101.0 --crate-type cdylib -O -C panic=abort reuse/bulk.rs -o reuse/libbulk.so` and copy libbulk.so to libpage.so in reuse. With the node stopped, run reuse/build.sh and reuse/go.sh. Once ready, run reuse/next.sh in another shell followed by the large.py and retire.py scripts with PYTHONPATH=. and arguments reuse large or reuse retire. Use empty results paths because block logs append. Touch reuse/stop, wait for shutdown and run spike/restore.sh. No full repository gate was run for these isolated overlays.


## Counter reconciliation

The mapped probe file persists across server restarts. Its cumulative arena count exceeded reclamations by 640 after the final GC. The previous JVM had run the same pre-timing semantic checks and exited without a final collection. Repeating those checks with GC in the current process independently accounted for exactly 640 loans (240, 240 and 160) and 640 returns. The residual is consistent with the previous process. There was no reset at startup to prove its origin. Similarly, the historical six unmatched Netty retains were present in the earlier spike. The difference did not increase between snapshots in balance.log. Within the isolated 256-request checks and the repeat checks, Netty retains and releases matched. Measurement blocks used differences throughout.

The custom cache had 1,088 new allocations for 1,280 loans in the isolated top-100 check. None of the exposed buffers returned within that burst. All returned after explicit GC. Forced collections were diagnostic and were excluded from all throughput and latency results.
