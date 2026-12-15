# Streaming JSON search on local shards

The [borrowing reader and HTTP streaming benchmark](wire.md) compares
scalar and SIMD parsing, socket latency, allocation volume and peak memory.

See the [extended NDJSON experiment](extended.md) for Boolean queries,
point ranges, analyzed matches and numeric aggregations.

The [Rust runner](local_search.rs) and [Java runner](LocalSearch.java) take
the same raw UTF-8 request bytes and produce JSON from the same Java-written
Lucene shards. Each engine keeps its own candidates through global reduction
and fetches only the winning hits.

```json
{"query":{"term":{"bucket":"3"}},"size":10,"from":0}
```

## What streams

- [request.rs](request.rs) checks complete bodies with a small cursor that
  recognizes the supported keys in any order, validates punctuation, limits
  and the end of input, then copies the borrowed ASCII term into a reusable
  query. Escapes, non-ASCII values and unrecognized input go through the
  `oss_rest::json::Tokenizer` from `opensearch-serverless` (tested at
  `681adfdcf`). Fragmented bodies use the tokenizer directly. Neither path
  builds an intermediate JSON tree.
- The fixture supports a single keyword field, string terms up to 256 UTF-8
  bytes, size 1–100 and from + size up to 107 to exercise offset 7. The
  defaults are 0 and 10 for from and size. The parser rejects duplicate
  options and unsupported shapes. This is a benchmark subset of the DSL.
- Java parses the same byte arrays using Jackson Core's streaming parser
  and constructs a Lucene TermQuery. Both runners verify each parsed query
  and page window against the expected values.
- Both writers reuse 8 KiB output buffers, flush at request boundaries and
  insert trusted binary JSON sources without decoding them. Rust uses itoa
  and ryu for numbers and reuses stored chunks on nearby reads. Java uses
  Lucene's StoredFields visitor and ASCII metadata strings. Large responses
  cross buffer boundaries. Timed output goes to a discard sink. Verification
  uses a file sink with the same buffer size and serialization code.

## Reproduce

Use JDK 25, the repository toolchain, Python 3, a local serverless checkout
and existing jars. The build script creates a standalone Cargo manifest under
`target/coordinator-stream` using local path dependencies. Neither workspace
manifest changes. From the repository root on a native host, run the following
with paths adjusted to the two jars. Append `.exe` to the binary on Windows.

```sh
python3 opensearch-plugin/tools/coordinator/build.py ../opensearch-serverless
python3 opensearch-plugin/tools/coordinator/compare.py \
  /path/to/lucene-core-10.5.1.jar /path/to/jackson-core-2.22.3.jar \
  target/release/coordinator-stream --out target/stream-shards-1
```

Use a fresh output directory. It retains raw nanoseconds per request for
every batch. Java generates 64 single-segment shards of 4,096 documents each
once. The field has no norms. Stored JSON includes a unique ID and UTF-8
text. Each process searches the first N shards sequentially with query caches
off, using score, shard and document order. The response contains an exact
total and an array of hits with shard, local document ID, score and source.

## Results

Windows, Rust 1.97.1 release, JDK 25, Lucene 10.5.1 and Jackson 2.22.3.
The Java process uses a 512 MiB heap, two active processors, the Vector API,
`-Xbatch` and `-XX:CompileThresholdScaling=0.25`. The table covers parsing,
search, reduction, source fetch and JSON output (`stream`).

| Shards | Hits | Java (µs) | Rust (µs) | Java/Rust | Java first | Rust first |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 10 | 22.57 | 11.21 | 2.01x | 2.02x | 2.00x |
| 1 | 100 | 196.32 | 24.32 | 8.07x | 8.16x | 7.99x |
| 2 | 10 | 27.16 | 15.00 | 1.81x | 1.87x | 1.75x |
| 2 | 100 | 199.92 | 30.47 | 6.56x | 6.65x | 6.47x |
| 8 | 10 | 52.60 | 31.39 | 1.68x | 1.70x | 1.65x |
| 8 | 100 | 237.49 | 60.94 | 3.90x | 3.95x | 3.85x |
| 32 | 10 | 157.84 | 95.30 | 1.66x | 1.67x | 1.65x |
| 32 | 100 | 405.82 | 203.09 | 2.00x | 2.32x | 1.75x |
| 64 | 10 | 301.26 | 182.33 | 1.65x | 1.68x | 1.62x |
| 64 | 100 | 614.50 | 338.40 | 1.82x | 1.82x | 1.82x |

Both orders matched all 180 response pairs, including an absent term,
offsets 0 and 7, exact totals, hit order, binary32 scores and stored sources.
The timed workload rotates eight matching terms with offset 0. Each process
gets 12,000 mixed warmups followed by 256 warmups per case and 21 timed
batches of 32 requests (2,048 for parser-only cases). Times average the two process medians of batch
cost per request. Ratios divide Java time by Rust time.

The parser-only control takes the median of the 20 case medians across
both processes for each implementation. Jackson and the Rust fast path
receive a complete byte array. Java creates a new term query while Rust
reuses one. Only the keyword varies across eight one-digit values at each
page size. These are hot, predictable inputs.

| Request decoding and query construction | ns/request |
| --- | ---: |
| Jackson Core | 187.5 |
| Serverless tokenizer, 16-byte chunks | 181.5 |
| Serverless tokenizer, complete body | 172.0 |
| Specialized complete-body decoder | 20.0 |

The specialized path saves 152 ns versus the complete-body tokenizer on
this fixture. At 64 shards and 100 hits, search plus reduction (`reduce`)
took 417.83 µs in Java and 317.01 µs in Rust. The prepared-query path through
JSON output (`full`) took 610.79 and 338.91 µs respectively. The large
single-shard top-100 ratio depends on the fixture's stored-field access and
serializer implementations. These timings do not isolate any one optimization.

Index generation, opening readers, loading the input bytes, verification
and disk output are outside the timers. This in-process experiment excludes
REST, FFI, distributed transport, authorization, tasks and network backpressure.
A real plugin must respect the authorized view and source filtering before
writing any raw stored bytes.
