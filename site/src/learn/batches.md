# Read a committed snapshot

To analyse a committed index in Python, open a stable copy your process can read. The scan returns Arrow batches, so you can process the first rows while the remaining rows are still being read.

![Index snapshot → Scan → Arrow batches](../img/flow-batches.svg)

Follow the [Python setup](../guides/arrow.md#set-up-python) to install the library separately from the plugin. Point the example at a dedicated export or a stable snapshot.

```python
import lucene_arrow as la

logs = la.Table("/data/index", "logs", {"ts":"long", "host":"keyword", "status":"long"})
reader = logs.scan(columns=["ts", "host"], filters=[("status", ">=", 500)], limit=1000)
for batch in reader:
    print(batch.num_rows, batch.schema.names)
```

The filter reads status even though the result only projects timestamp and host. A narrow batch reduces conversion and transfer. Consuming batches incrementally avoids collecting the whole result in Python. The Arrow C stream interface passes buffers between runtimes, but decoding compressed values and building arrays still takes work.

## Verify pushdown

Compare the projected result to the same predicate over a full read of a small committed fixture. Fix the commit for both runs. Verify missing values and compare row identities before timing. A limit without an explicit order does not select the newest rows.

## Run the scan on Spark

When the scan moves to a cluster, each executor needs access to the data. Spark 4.0 uses the DataSource V2 connector. Inspect the physical plan for pushed filters and projected columns, then account for any filters Spark applies after the scan. Keep the library and connector available to the executors. [Column kinds and options](../reference/arrow-source.md).
