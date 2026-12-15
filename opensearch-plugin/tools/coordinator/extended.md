# Boolean, point range, analyzed match and numeric aggregations

Build as in the [term experiment](README.md), then run the extended suite in a fresh output directory.

```sh
python3 opensearch-plugin/tools/coordinator/compare.py \
  /path/to/lucene-core-10.5.1.jar /path/to/jackson-core-2.22.3.jar \
  target/release/coordinator-stream --extended --out target/extended-1
```

## Framing and supported requests

[Extended Rust runner](extended.rs) feeds the serverless `ndjson::Splitter`
borrowed slices. Each header must be an empty object. A body is one JSON
line. CRLF works across chunk boundaries. The last line must end in LF.
A regular pretty-printed JSON body goes straight to the tokenizer without
line splitting. This benchmark runs separate searches with multi-search
framing. It does not implement OpenSearch's multi-search endpoint or its
response envelope.

Complete batches try the [compact decoder](compact.rs) per body. It handles
compact ASCII keys and values and emits a bounded token list. A miss goes
through the streaming tokenizer, as do fragmented batches. The planner is
shared. It rejects unknown keys, duplicated clauses, overflowing exclusive
bounds and unsupported shapes. A malformed later line can follow earlier
completed callbacks. No production fallback should replay an emitted result.

- **bool** combines a required bucket term, a numeric filter, a prohibited
  numeric interval and an optional scoring interval. Nonempty arrays of
  term and range leaves are supported. No nested Boolean queries or custom
  minimum-should-match values.
- **range** uses signed 64-bit LongPoint prices with two bounds. Both
  inclusive and exclusive endpoints are tested, including negative prices.
- **match** runs the standard analyzer on the body field, with OR semantics
  over analyzed terms, case folding and punctuation. No custom mappings.
- **stats, avg and sum** run one named metric on a bucket-filtered single-valued
  long doc-values field with every eleventh value absent. The Java reference
  is a purpose-built Lucene SimpleCollector. Rust uses the general
  `lucene_aggs::metric_aggs::aggregate_sliced_counting` path. Cross-shard
  averages use summed values divided by the total count of present values.
  The input values have exactly representable sums. The experiment says
  nothing about arbitrary floating-point precision or multi-valued fields.

## Checks and timing

The [driver](extended.py) generates eight timed bodies per shape plus a
ninth empty-result case for verification. It compares both engines' parsed
responses including ordered hits, binary32 scores, stored JSON, totals and
metrics. A separate Python calculation derives fixture totals and metric
values. All 162 cases matched in each run order. Rust also compares
one-byte, 13-byte and complete input plans, including a check that each
fixture hits the compact path.

Same host, versions and JVM flags as the term benchmark. Both runners
read the same 64 Java-written shards sequentially. Each shard has 4,096
documents in one segment. Top hits use size 10, alternating offsets 0 and 7.
Aggregation requests use size zero. Each shape warms up on 384 batches of
eight one-shard requests, then each case warms up on another 16 batches.
Each timing is the mean of two process medians of 15 samples. Each sample
covers 16 searches or 1,024 parser-only requests. The second round reverses
the process order. Times are microseconds per individual request.

The parse phase includes NDJSON framing and query construction, including
analysis. Stream includes all of that plus shard execution, reduction,
fetch when applicable and buffered JSON output. Both timed paths get
contiguous input. A separate fragmented Rust parser control with 64-byte
chunks took 1.308 µs for bool, 0.424 for range, 0.607 for match, 0.527 for
stats, 0.520 for avg and 0.523 for sum.

| Phase | Shape | Shards | Java µs | Rust µs | Java/Rust | Java first | Rust first |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| parse | bool | 1 | 1.412 | 0.717 | 1.97x | 2.24x | 1.70x |
| parse | range | 1 | 0.404 | 0.238 | 1.69x | 1.69x | 1.69x |
| parse | match | 1 | 0.627 | 0.455 | 1.38x | 1.39x | 1.37x |
| parse | stats | 1 | 0.424 | 0.289 | 1.46x | 1.48x | 1.44x |
| parse | avg | 1 | 0.424 | 0.285 | 1.49x | 1.51x | 1.47x |
| parse | sum | 1 | 0.429 | 0.285 | 1.50x | 1.55x | 1.46x |
| stream | bool | 1 | 78.187 | 62.887 | 1.24x | 1.30x | 1.19x |
| stream | range | 1 | 30.812 | 19.640 | 1.57x | 1.54x | 1.60x |
| stream | match | 1 | 37.687 | 22.887 | 1.65x | 1.63x | 1.67x |
| stream | stats | 1 | 9.556 | 18.369 | 0.52x | 0.52x | 0.52x |
| stream | avg | 1 | 9.137 | 17.566 | 0.52x | 0.51x | 0.53x |
| stream | sum | 1 | 9.184 | 17.556 | 0.52x | 0.52x | 0.52x |
| stream | bool | 8 | 324.774 | 410.772 | 0.79x | 0.80x | 0.78x |
| stream | range | 8 | 99.897 | 90.168 | 1.11x | 1.10x | 1.12x |
| stream | match | 8 | 131.725 | 80.022 | 1.65x | 1.57x | 1.73x |
| stream | stats | 8 | 70.537 | 195.428 | 0.36x | 0.36x | 0.36x |
| stream | avg | 8 | 69.046 | 187.018 | 0.37x | 0.36x | 0.38x |
| stream | sum | 8 | 67.713 | 187.071 | 0.36x | 0.36x | 0.36x |
| stream | bool | 64 | 2340.765 | 3193.215 | 0.73x | 0.73x | 0.73x |
| stream | range | 64 | 652.550 | 647.913 | 1.01x | 1.00x | 1.01x |
| stream | match | 64 | 921.994 | 528.056 | 1.75x | 1.74x | 1.75x |
| stream | stats | 64 | 568.559 | 1500.528 | 0.38x | 0.37x | 0.39x |
| stream | avg | 64 | 549.672 | 1454.781 | 0.38x | 0.38x | 0.38x |
| stream | sum | 64 | 566.340 | 1462.324 | 0.39x | 0.37x | 0.40x |

A prior paired run saw 64-shard Rust stats vary from 0.24× to 0.36× of Java
speed, so use the results as directional. The repeat above still shows a
clear gap. Sub-microsecond decoder changes cannot close a roughly 900 µs
metric gap. Profile the shard collector, doc-values reads and setup costs
before attributing the gap to any one component. No HTTP, network, FFI,
security or distributed scheduling costs are included.
