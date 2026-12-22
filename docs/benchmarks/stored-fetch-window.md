# Stored-field fetch windows

The accelerated fetch phase sorts a private copy of up to 10,000 document IDs together
and plans one run per leaf for up to 512 leaves, preserving the previous leaf limit. Native prefetch hints still cover at most 1,024 IDs per
call, with a cancellation check between calls. A frame holds at most 32 documents
or 64 KiB. The caller retains its original hit order and visitor ownership rules.
A page beyond 10,000 IDs still sorts in chunks of 1,024. Single reads remain a
fallback for hits outside a plan or too large for a frame.

The per-thread plan keeps space for 1,024 IDs. Larger plans temporarily use a
10,000-ID array until fetch end. At 10,000 hits the two private arrays together
cost about 76 KB more than the previous scratch space, charged to the request.
The optimization does not change the direct shard fetch path.

## Measurement

OpenSearch 3.9.0, Linux x86-64 under WSL, four logical CPUs, 2 GiB heap, one
shard without replicas. Both local builds used the same native library and the
same experimental query changes. Only the fetch plan differed. A frequent
term returned 10,000 score-ordered hits without source on 40,000 documents.
Request caching was off. These are medians of 40 alternating requests per
build after warmup. Calls were counted in separate instrumented runs.

| Segments | Earlier median | Larger plan | Batch reads before / after | Individual reads before / after |
|---|---:|---:|---:|---:|
| One | 153.94 ms | 12.68 ms | 924 / 313 | 8,976 / 0 |
| Four equal | 148.18 ms | 12.82 ms | 924 / 315 | 8,976 / 0 |

Previously each separately sorted chunk could revisit the same leaf. The plan
kept only its first chunk and repeatedly sought within that partial list.
The regression test uses a reversed page spanning two leaves and requires
every document to come from the batch with the correct stored value.
These measurements describe a warm synthetic workload. They do not predict
remote storage latency or performance above the planning cap.
