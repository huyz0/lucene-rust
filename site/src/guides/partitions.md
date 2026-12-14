# Partitions and sorted indices

A search for one tenant can spend much of its time skipping other tenants’ documents. You can sort documents by tenant within each segment or group documents by tenant when building segments. The same choice applies to other keys such as time buckets. Both layouts are fixed at index creation, so choose from the tenant distribution first (table below).

| | Index sort on the key | `index.segment_partition.field` |
|---|---|---|
| What it does | Documents are ordered by the key inside every segment. A `term` filter on the sort's first field becomes one run of document ids. | Every segment holds one partition's documents, and merges never mix partitions. |
| Fits | Many partitions (thousands of tenants) | A modest number of sizeable partitions: time buckets, regions, large tenants |
| Cost | Indexing 18% slower, refresh about 3 times longer, merges 1.4 times longer (full text, 2M documents, 1,000 tenants) | One segment per active partition at every refresh |
| Settings | `index.sort.field`, `index.sort.order` | `index.segment_partition.field` |

| Tenant distribution | First layout to measure | Failure mode |
|---|---|---|
| A few large regions | `index.segment_partition.field` | Extra buffers and refresh work |
| Thousands of tiny tenants | Index sort by tenant | Sorting cost; conflicts with realtime search |
| Several large tenants and a long tail | Sorted IVF with `index.knn.ivf.partition_min_vectors` (0 keeps whole-field clustering) | Unfiltered queries may visit more clusters |

Keep the tenant filter in the query even when every segment currently holds one tenant: layout is locality, not a constraint. Replay the busiest, largest and smallest tenants separately, since a strong mean hides a long tail. Related: the [permission-filter recipe](../vectors/pages.md).

Settings: [Partitions and index sorting](../settings.md#partitions-and-index-sorting). Both stay readable
by stock OpenSearch and Lucene.

## Sort by the key

```json
PUT /events
{ "settings": { "index.engine.accelerated": true,
                "index.sort.field": ["tenant", "ts"], "index.sort.order": ["asc", "desc"] },
  "mappings": { "properties": { "tenant": { "type": "keyword" }, "ts": { "type": "date" } } } }
```

Filters on the leading sort fields, as `term` on a keyword or a range on a number, are matched as a
run of document ids and the other clauses skip straight to it. A filter on the tenant plus one on time
folds into one run. On 2M documents and 1,000 tenants (Zipf sized), a small tenant's term query took
about 25 µs on a tenant-then-time sort against 506 µs unsorted, and a time-ranged one 11 µs against
48 µs; large tenants gain less (79 against 390 µs). The [partitioned text search](../reference/benchmarks/fts-partition.md)
and [partition write cost](../reference/benchmarks/partition-cost.md) reports have the full tables.

Things to know:

- Sort by the tenant **and** time when queries filter on both. The tenant alone gains less on ranged
  queries.
- It is a query-side layout. It does not make merges or indexing faster; plan for the refresh cost.
- Sort by the key your queries filter on. In the vector measurements, sorting by time alone made
  tenant-filtered searches 2 to 12 times slower than unsorted.
- For vectors it costs nothing measurable on HNSW. For IVF, set `index.knn.ivf.partition_min_vectors`
  so large tenants get their own clusters ([Vector search](vector-search.md#filtering-and-partitions)).
- Index sorting is refused together with [realtime search](realtime.md) and on indices created before
  3.2.0.

## Keep partitions in their own segments

```json
PUT /logs-2026
{ "settings": { "index.engine.accelerated": true, "index.segment_partition.field": "region" } }
```

A document's partition is the field's value on the document (the root of a nested block): a keyword's
or ip's value, a number's or a date's. The smallest value counts when there are several. Documents with
no value, and delete tombstones, share a default partition. A field held only as analyzed text is
refused.

- Use it **instead of an index per partition**, which multiplies shards and their memory.
- The writer keeps one indexing buffer per partition in flight, up to 1,024, all under the shard's
  indexing buffer. The largest flushes when the buffer fills, and a refresh flushes them all, one segment
  per partition. Past 1,024 partitions in flight, segments get small.
- Do not use it for thousands of small tenants. In the measured bench, 1,000 tenants in segments of
  their own gave 756 documents per second, 65 s refreshes and 4,687 segments for 200,000 documents.
  Sort by the key instead.
- A document that moves to another partition on update has its earlier version soft deleted wherever it
  is. A partition whose value is `-2` shares segments with the default partition.
- Each segment records its partition as OpenSearch's context-aware segments do, so OpenSearch's own
  engine reads and merges them alike. OpenSearch's `index.context_aware.enabled` setting itself is
  still refused. An index served by OpenSearch's engine ignores the setting.
