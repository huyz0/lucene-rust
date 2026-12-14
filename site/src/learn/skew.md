# Choose a tenant layout

A tenant with a few hundred documents can share an index with one that has millions. A query for the smaller tenant may still visit many segments. Keeping related documents close together can reduce that work.

![Tenant key → Sort within segments → Filtered search. Partition key → Separate buffers → Merge policy](../img/flow-skew.svg)

A tenant filter is a logical constraint. Sorting and partitioning change physical locality. Keep the filter even when every segment currently contains one tenant.

| Distribution | First layout to measure | Failure mode |
|---|---|---|
| A few large regions | Separate partition segments | Extra buffers and refresh work |
| Thousands of tiny tenants | Sort by tenant | Sorting costs and conflict with realtime search |
| Several large tenants and a long tail | Sorted IVF with a clustering threshold | Unfiltered queries may visit more clusters |

## Measure the tail

Capture document counts and request rates per tenant. Replay the busiest, largest and smallest tenants separately. Compare unfiltered searches, a single tenant and a multi-tenant union. Report refresh duration, segment count, indexing throughput, p95 and filtered recall. A strong mean can hide a long tail.

`index.segment_partition.field` controls segment placement. `index.knn.ivf.partition_min_vectors` controls clustering inside sorted IVF fields. Setting the latter to zero keeps whole-field clustering. Compare [partition costs](../reference/benchmarks/partition-cost.md) with the [permission-filter recipe](../vectors/pages.md).

Once you know how many tenants dominate the workload, [choose the index settings](../guides/partitions.md) and replay the same queries.
