# How to read these reports

- **Ratios.** A ratio above 1 means the plugin is faster (or uses less of the resource) than the baseline
  the report names. The baseline is usually stock OpenSearch 3.x with the same index settings, or stock
  Lucene for engine-level reports. Reports with a baseline of Faiss or hnswlib say so in the table.
- **Machines.** Most reports run on a 4-vCPU cloud VM with one search thread, so a latency is a
  single-query latency, not a throughput. Larger runs (40 million documents, 19 GB of index) ran on a
  workstation with a 13th-generation Intel desktop CPU. Each report's setup section names its machine;
  the recorded environment is on the [Environment](../reference/benchmarks/environment.md) page.
- **Warm and cold.** Latency tables are warm unless a column says cold. Memory-budget reports (disk
  layouts) simulate a page cache of a stated size and add a stated cost per round trip to the CPU time.
- **Recall.** Vector reports give recall at 10 against exact ground truth and compare settings at the
  same recall, not at the same parameters.
- **Reproducing.** Each report names its script (`scripts/bench-*.sh` or `benchmarks/*/README.md`). The
  numbers carry the date they were taken; a later change can move them, so rerun before relying on one.
- **What is not claimed.** The reports measure speed and resource use against stock. Whether results are
  identical is checked by the differential tests, not by these reports; where a deviation exists, the
  report or [Compatibility](../reference/compatibility.md) says so.
