# Columnar doc values

Numeric and date doc values in Lucene are written per segment in one shape. The plugin can write them
as adaptive blocks: delta, common-divisor, decimal and bit-packing chosen per 128 values, with
statistics per 1,024 documents. Timestamps and decimal doubles come out several times smaller, and
aggregations fold whole windows from the statistics where a column is clustered in document order,
which is the shape of log and metric data.

Settings: [Doc values, codecs and merges](../settings.md#doc-values-codecs-and-merges).

## Opt in with `auto`

`index.codec.adaptive_doc_values` defaults to what `indices.codec.adaptive_doc_values.default` says,
and that defaults to `false`, because stock OpenSearch cannot read the adaptive format. Set it to `auto` (the
recommended opt-in) and:

- A shard decides once, from its first 65,536 documents. If any single-valued numeric column is clustered
  in document order (a timestamp in arrival order, an index sort key), it writes the adaptive format;
  otherwise it keeps stock doc values. Until then it writes stock segments. The choice is kept in the shard's
  commit and merges write it.
- On 1M-document indices, `auto` chose the adaptive format for time-ordered logs and for taxi trips in
  file order (aggregations 0.54 and 0.61 times stock's time; stores 27% and 38% smaller) and kept
  stock doc values for the same trips shuffled. Forcing `true` on the shuffled data made filtered
  metrics up to 1.5 times slower, which is why `auto` is the recommended opt-in rather than `true`. No response differed.
- Leaving it off costs, on the same 1M-document runs: aggregations 0.78 instead of 0.54 times stock's time on logs,
  0.66 instead of 0.61 on taxi trips; stores 14% and 43% larger.
- Set the index setting to `true` to always write it, or `false` to keep stock's.

## The compatibility trade-off

Only nodes running this plugin read adaptive segments. If you need an index a stock node can open:

- Leave `indices.codec.adaptive_doc_values.default` at `false` (the default; dynamic), or set the index
  setting to `false`.
- To go back on an existing index, close it, set `false`, reopen it and force-merge. That rewrites every
  segment stock-readable.

Only `true` is stored in a new index's settings; `auto` and `false` leave the setting unset so a node
without the plugin still opens it.

## The logs preset

The `logs_preset@settings` and `logs_preset@mappings` component templates bundle this with the other
log-friendly choices (the accelerated engine, an index sort on `@timestamp`, paged zstd stored fields, zstd
term blocks). Name them in an index template's `composed_of`. See [Logs preset](../reference/logs-preset.md).
The preset maps `trace.id` and `span.id` as `hex_id`, a field type that indexes lowercase hex ids as their bytes.
