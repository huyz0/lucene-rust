# Follow a shard request

Follow a search from the OpenSearch endpoint to one shard. The top row shows the accelerated query phase. The lower row shows how OpenSearch handles an unsupported query. Adding a sort can change which path the query takes.

![Java plugin → Native boundary → Engine. Unsupported shape → Standard execution → Response](../img/flow-execution.svg)

To run the query phase natively, the plugin must be able to encode the clauses, sort and collectors. The Java side passes an encoded request through Panama to `liblucene_ffi`. The engine decodes it, searches the reader's segments and returns buffers for the plugin to consume.

OpenSearch then fetches the selected hits. It can use the native reader for stored fields such as `_source` independently of the query path. The index setting `index.fetch.accelerated` controls those reads.

When OpenSearch supplies the hit IDs in advance, the first stored-field read can fetch up to 32 documents from the same leaf in one call. Each batch holds at most 64 KiB of encoded data. The visitor still reads one hit at a time. The plugin discards the plan when the fetch phase ends or fails. Live documents, derived source and hits too large for the buffer keep their individual read paths. OpenSearch handles JSON output and the HTTP connection.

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
