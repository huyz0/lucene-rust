# Follow a shard request

![Java plugin → Native boundary → Engine. Unsupported shape → Standard execution → Response](../img/flow-execution.svg)

The OpenSearch plugin evaluates eligibility for each shard request. A query encoder must cover its clauses and the surrounding sort, collectors and fetch options. The Java side passes an encoded request through Panama to `liblucene_ffi`. The engine decodes it, searches the reader's segments and returns buffers for the plugin to consume.

## Find the boundary

Start with a term filter and `size: 0`. Repeat with hits and then with highlighting. Compare deltas in `GET /_plugins/accelerated/stats` around each request on a quiet node. A working REST response alone cannot distinguish accelerated execution from standard execution. Use the [request matrix](../reference/accelerated-queries.md) to identify unsupported combinations.

An ineligible request can run on the standard path even when the shard uses the accelerated writer. A write error is different. Inspect the shard and its recovery state before retrying ingestion.

## Where to follow the code

| Question | Start here |
|---|---|
| Can the request be encoded? | Java plugin query and aggregation encoders |
| How does the call return an error? | `lucene-ffi` handle validation, panic guard and last-error slot |
| What does the request mean? | `lucene-engine` request decoding and orchestration |
| How are results collected? | `lucene-search` and the relevant feature crate |
| How are bytes decoded? | `lucene-index`, `lucene-codecs` and `lucene-store` |

The [architecture sequence](../architecture.md#one-search-call) shows buffer ownership. The [feature matrix](../reference/feature-matrix.md) separates supported behaviour from execution placement.
