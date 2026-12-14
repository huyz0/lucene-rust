# How to read these reports

Reports are not directly comparable: some time the engine alone, others include the trip through OpenSearch. Identify the timed operation, the baseline and the cache state before comparing rows.

- **Ratios.** A ratio above 1 means the plugin is faster (or uses less of the resource) than the baseline
  the report names. The baseline is usually stock OpenSearch 3.x with the same index settings, or stock
  Lucene for engine-level reports. Reports with a baseline of Faiss or hnswlib say so in the table.
- **Machines.** Most reports run on a 4-vCPU cloud VM with one search thread, so a latency is a
  single-query latency, not a throughput. Larger runs (40 million documents, 19 GB of index) ran on a
  workstation with a 13th-generation Intel desktop CPU. Each report's setup section names its machine;
  the recorded environment is on the [Environment](../reference/benchmarks/environment.md) page.
- **Warm and cold.** Latency tables are warm unless a column says cold. Some disk reports model a cache miss by adding a cost per round trip. The [cold IVF trials](../reference/benchmarks/ivf.md#cold-rerank-reads) time direct reads. Keep simulated and measured latency separate.
- **Recall.** Compare vector searches at similar recall against exact neighbours. If two runs recover different fractions of the true top ten, report both recall values alongside latency.
- **Reproducing.** Each report names its script (`scripts/bench-*.sh` or `benchmarks/*/README.md`). The
  numbers carry the date they were taken; a later change can move them, so rerun before relying on one.
- **Correctness.** Differential tests compare results with the reference implementation. Check the report and [Compatibility](../reference/compatibility.md) for known differences before treating two timings as equivalent work.
