# Native stored fields under Security on the standard engine

The [cloud fetch follow-up](../cloud/README.md) explains why single-shard searches still made one native read per hit and measures deferred batching. The earlier results below are unchanged.

The change activates native fetch on the secured standard engine. The measurements do not support promoting it to main for performance.

The [routing checks](verification.txt) report plugin jar, route, accelerated queries, accelerated stored-field reads and errors. The original jar recorded zero accelerated reads. The updated jar recorded exactly 100 per request across NodeClient, HTTPS and gRPC. The [security test](../../../../opensearch-plugin/e2e/standard_fetch.py) also compared Java and accelerated results for an administrator and a reader with document filtering, field exclusions and masking. It checked denied access, concurrent readers, explicit sorting and switching fetch off again. Both jars passed. This check uses a separate two-batch index.

## Throughput relative to Java fetch

| Route | 1 client | 8 | 32 | 64 |
| --- | ---: | ---: | ---: | ---: |
| NodeClient | 1.046 | 0.975 | 0.959 | 0.991 |
| HTTPS | 1.037 | 1.079 | 1.155 | 0.958 |
| gRPC | 0.980 | 0.986 | 1.005 | 1.010 |

[Comparison data](comparison.csv) includes all four forks, wins, rates, latencies and window CPU. Ratios are geometric means of paired rates. Other columns are medians across JVMs, so dividing two median rates can give a different answer. At 32 clients NodeClient lost all four comparisons. At 64 clients gRPC p99 rose from 32.05 to 35.81 ms. The count-only controls fluctuated even though neither arm fetched any documents.

The strongest short result, HTTPS at 32 clients, won three of four pairs. A [fresh JVM confirmation](fetch-5.csv) used 40 seconds of warmup and six pairs of 15-second windows with each arm first three times. Native fetch lost every pair. The paired throughput ratio was 0.946, p95 was 1.037 and p99 was 0.990. Median server CPU per request rose from 1.399 to 1.493 ms. These six pairs share a JVM and do not establish a universal regression. Across the original twelve page cells the equal-weight geometric mean was 1.014. No large gain reproduced.

## Scope and reproduction

Use the [layer fixture](../README.md) in a disposable sbx. Stock OpenSearch 3.9.0 built the [single segment](segments.json) with 65,536 documents. The timed workload used an authenticated reader with full read access to this index. The query path stayed accelerated for both arms. Only `index.fetch.accelerated` changed on the same node. The Java arm therefore measures Java fetch on the patched plugin. A comparison against a stock OpenSearch installation would include other differences.

Four fresh JVMs each ran two shuffled warmup rounds of five seconds per route and arm, followed by randomized cells with balanced within-pair order and four seconds per measurement. Every page returned 100 hits. Query and fetch counters include worker warmup. CPU covers the whole invocation and RSS is a snapshot. These runs do not measure peak memory, allocations, distributed search or restricted-user throughput. The four-fork measurements preceded a startup-only change to resolve the reflective factory field during node initialization. The final routing checks and confirmation used that change.

After the parent setup, stage these scripts beside `layers.py` and make `standard_fetch.py` available in the plugin e2e directory. Supply separately built plugin jars from `271c63207` and the patched checkout. The verification script replaces the jar in the stopped disposable installation and leaves the candidate installed. Run from `/tmp/hot` with fresh output paths.

```bash
source env32.sh
unset JAVA_OPTS
export PYTHONPATH="$PWD/repo/benchmarks/native-node:$PWD/repo/opensearch-plugin/e2e"
python3 verify_fetch.py --baseline baseline.jar --candidate candidate.jar
python3 paired_fetch.py
python3 paired_fetch.py --confirm
mkdir secured-fetch
cp fetch-{1,2,3,4,5}.csv segments.json secured-fetch/
python3 analyze_fetch.py secured-fetch > secured-fetch/comparison.csv
```
