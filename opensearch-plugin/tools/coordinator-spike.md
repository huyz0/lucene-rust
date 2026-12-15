# Should the plugin move top-hit reduction into native code?

The [follow-up benchmark](coordinator/README.md) keeps hits in each engine
from shard search through JSON output and compares both paths on the same files.

The experimental `accelerated_merge_probe` phase processor runs between query
and fetch in the existing plugin. It copies plain score hits and times an
additional Lucene merge. OpenSearch still owns the request, security context,
real reduction, fetch and response. No new REST handler or transport action is
registered. The old direct search shortcut has been removed. The probe runs only in pipelines that explicitly enable it.

## Try it on a test cluster

Install the spiked plugin on all nodes. Use a test index with two or more
primary shards and hits on several shards. Run the same search with and
without the pipeline, keeping the index unchanged.

```http
PUT /_search/pipeline/merge-probe
{
  "phase_results_processors": [{"accelerated_merge_probe": {}}]
}

POST /products/_search?search_pipeline=merge-probe
{
  "query": {"match_all": {}},
  "from": 1,
  "size": 10
}
```

Look for `accelerated_merge_probe` in the coordinator log. Each sample reports
shard count, candidate count, page length and merge nanoseconds. The timer
excludes copying, logging, dispatch, network, fetch and serialization. The
extra work increases request time. Keep the pipeline off for latency tests.

The experiment samples 2–64 shards with a result window up to 100. Missing
or consumed results, explicit sorts, aggregations, collapse, search_after,
rescore and special hit types can leave no sample. A sample does not prove
the request is eligible for a replacement execution path.

Before promoting this experiment, verify identical hits, totals, scores,
masked fields, visible sources and denial behavior with and without the
pipeline for distinct restricted roles. Check task cancellation, failures
and partial reductions on a real cluster. No such cluster result is implied
by the standalone check.

## Repeat the local experiment

From the repository root with JDK 25 and the extracted distribution:

```sh
lib=target/opensearch-dist/3.9.0/lib
javac -proc:none -cp "$lib/*" -d target/probe \
  opensearch-plugin/src/main/java/org/lucenerust/opensearch/CoordinatorProbe.java \
  opensearch-plugin/tools/CoordinatorProbeCheck.java
java -Xmx256m -XX:ActiveProcessorCount=2 -cp "target/probe:$lib/*" \
  org.lucenerust.opensearch.CoordinatorProbeCheck
```

Use a semicolon between classpath entries on Windows. The harness measures
the median of 21 batches of 1,000 operations after 10,000 warmups on fixed,
hot inputs. Packing writes the doc ID and score of every candidate into
reused off-heap memory. Shard lengths are implicit. This excludes any native
call, native merge and output conversion.

| Shards | Hits per shard | Lucene merge (ns) | Pack only (ns) |
| ---: | ---: | ---: | ---: |
| 2 | 10 | 300 | 164 |
| 2 | 100 | 710 | 74 |
| 8 | 10 | 192 | 112 |
| 8 | 100 | 1112 | 284 |
| 32 | 10 | 824 | 369 |
| 32 | 100 | 1900 | 1409 |
| 64 | 10 | 608 | 728 |
| 64 | 100 | 3563 | 2903 |

One exploratory Windows run used JDK 25, Lucene 10.5.1 and a local OpenSearch
3.10.0-SNAPSHOT classpath. Small differences can reflect JIT warmup and host
load. A repeat during the workspace gate saw 0.37–17.25 microseconds per
merge. At 64 shards and 10 hits, packing took longer than merging in both
runs. Treat this as an order-of-magnitude check. Replacing the merge
alone offers little room to save milliseconds. Profile shard
dispatch, queueing, fetch and response construction on secured multi-shard
requests before designing a new native interface.
