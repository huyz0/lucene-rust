# Five million documents on accelerated-core-3.9

**Preserve direct response slices through the HTTPS transport. Start with a Rust-owned batch for large, unrestricted responses.** The additional Netty allocator gave no clear incremental latency benefit in the twenty paired comparisons. Keep the existing small-source path. These are spike findings, with no production settings enabled by this branch.

[Interactive dashboard](batch/report.html) · [Latency, p95 and allocation tables](batch/README.md) · [Test design and limitations](batch/method.md)

## What changed along the response path

```mermaid
flowchart TD
    A[Security authorizes the search] --> B[Search and fetch hits]
    B --> C[Rust decompresses stored field blocks into scratch]
    C --> D[Write selected fields into one Rust page or Netty loan]
    D --> E[Java assembles metadata and read-only slices]
    E --> F[Original Security transport gathers a heap array]
    E --> G[Matching transport retains direct components]
    F --> H[TLS and socket]
    G --> H
    H --> I[Release page after last use]
    G --> J[Release unsent response on cancellation]
```

The fast path is for a local, single-leaf search with full source. Index read permission alone does not establish eligibility. Preserve authorization, document filtering, masking, field restrictions and source transformations. Use the standard path if eligibility or ownership is uncertain.

Stored field offsets delimit the serialized document. They do not specify the final response size. The decoder can reuse growable scratch while Rust writes selected fields into a bounded output page. A short Netty loan triggers a retry with an owned page. One page downcall replaces 10 or 100 document downcalls. Per-hit processing, decompression, a write into the page, TLS encryption and socket work remain.

## Results by investigation

| Investigation | Finding |
|---|---|
| [Lucene, OpenSearch, FFI and copies](comparison.md) | Top-10 accelerated text averaged 328.3 µs server time including 111.6 µs native. Stock OpenSearch averaged 563.5 µs. Separate [text](fts.md) and [vector](vec.md) profiles cover Java and native work. Nine registered upcall targets saw zero calls in the measured search pass. |
| [Fetch and transport](spike/README.md) | Fewer downcalls and fewer explicit copies did not reliably improve small responses. See the [path diagram](spike/response-path.html). |
| [Allocation and reuse](reuse/README.md) | The heap path won repeated top-100 text comparisons. The default Netty allocator reported zero direct arenas. The later pool experiment created one explicitly. |
| [Security CPU](security/README.md) | The plain-username fast path saved 31.9 µs text and 29.6 µs vector at the HTTPS boundary. All nine changes together saved 50.4 and 50.2 µs in the paired medians. Overlapping method effects cannot be added. These experiments are separate from response reuse. |
| [Post-authorization per-hit reuse](loans/README.md) | The original Security transport gathered every composed response on heap. Mean HTTPS latency rose 3.0% for ten hits and 0.6% for 100. |
| [Batch ownership and verified pooling](batch/README.md) | 180,480 timed requests across two experiments. With matching libraries and HTTPS, the first clear pool wins over the default were 16 KiB for ten hits and 8 KiB for 100. Without Security there was no clear latency crossover. |

The threshold observations apply to the pooled trial against its own default. They do not establish cutoffs for Rust ownership. At 64 KiB × 100 over HTTPS, default, Rust and pool averaged 18.774, 12.411 and 13.652 ms respectively. Pooling reduced JVM allocation from 9,558 to 3,085 KiB per request. Direct memory is excluded. Use within-JVM comparisons. These runs used one client and compressible padding.

## Packaging and lifecycle

The Security implementation JAR stayed unchanged during the ownership experiments. Align both bundled libraries, opensearch-netty4 and transport-netty4-client, with the fork. Updating only the former eliminated heap gathering but left 10,928,038 tracked bytes two seconds after the disconnect exercise. Both matched runs ended at zero. See the [failed check](batch/run/batch/testPoolSingle.check), [repeat](batch/run/batch/testPoolBoth.check) and [14 native fetch tests](batch/run/batch/unit.log).

Before production, verify mixed realistic documents, concurrent slow readers, disconnects, multi-shard and multi-segment requests, deletes, restricted searches, memory pressure and fallback. Account for incomplete pages, reserved arena space, response lifetime and repeated serialization. Targeted checks do not constitute a security audit.

## Recovering the experiments

The base revisions are lucene-rust 366d49be0a2aade6992cd7e220e3bcbb335f1055 and zeroio/OpenSearch c6a3b87f9bc39ba3a2064e62b478db125faf45fb. [Security CPU experiments](security/README.md) use a separate base. The narrow username optimization is recorded in the Security repository as 61b4c439e3095cf5e367e425b64fd6984093e30b.

The spike directory holds the original worktree diffs for both repositories. The reuse directory contains overlays. The loans directory records per-hit variants. For the final trials choose either batch or batch/pool, each against the original bases. Apply crates and opensearch-plugin patches in lucene-rust and server and modules patches in OpenSearch. These snapshots use benchmark probes and a prepared distribution. Do not stack alternative trials or deploy the instrumentation.

To regenerate the dashboard and CSVs offline, run these commands from the batch directory. Only Python 3 and Node are needed for analysis. The remaining harness excerpts document the original environment and depend on its disposable nodes and data.

```sh
python3 run/batch/analyze.py
python3 run/batch/pool/analyze.py
python3 run/batch/render.py
node run/batch/chart-test.js
```

## Archive verification

The offline scripts reproduced both pairs of CSVs and the HTML dashboard byte for byte against the original reports, and the chart test covered 40 selector states. Local documentation links and the settings documentation check passed. Full Docker and native gates stopped at their disk-space preflight checks. Archived unified diffs retain the single-space markers on blank context lines.
