# How adaptive blocks work

![Column → Encoding → Window statistics](../img/flow-columns.svg)

The writer can choose different encodings within one column. A time series with millisecond values near a common baseline needs few bits for deltas. Values such as 1000, 1050 and 1100 also share a step of 50. After subtracting 1000 and dividing by 50, the payload is 0, 1 and 2. The block also needs metadata to invert the transformation.

The implementation considers delta, common divisor, decimal and bit-packing choices per 128 values. Statistics cover 1,024 documents. When a collector covers a complete eligible window, it can use those statistics. A filter selecting isolated documents may require decoding values throughout the window.

## Check whether the layout pays

Build two copies in the same order. Compare adaptive encoding with stock-readable encoding on a broad aggregation, then a sparse filter. Record store bytes, aggregation time and merge throughput. Repeat with shuffled input to expose dependence on clustering.

The [auto policy](../guides/doc-values.md#opt-in-with-auto) samples the first 65,536 documents per shard. A sorted initial backfill can differ from later traffic. Keep the compatibility decision separate from the performance decision. Existing adaptive segments require compatible readers until rewritten.
