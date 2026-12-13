# Read a committed snapshot

![Index snapshot → Scan → Arrow batches](../img/flow-batches.svg)

Use the [Python setup](../guides/arrow.md#set-up-python) with a library build and a committed index at a path your process can read. The plugin distribution alone does not provide the Python module. Use a dedicated data export or a stable copy for offline analysis.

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

Spark 4.0 uses the DataSource V2 connector. Inspect the physical plan for pushed filters and projected columns, then account for any filters Spark applies after the scan. Keep the library and connector available to the executors. Flight SQL remains a design. [Column kinds and options](../reference/arrow-source.md).
