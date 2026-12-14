# The plugin against stock OpenSearch, 1M documents

How does enabling the plugin change the latency a client sees? These measurements include the OpenSearch request path on both nodes. For a comparison with the engine running on its own, see the [four baselines](stock-comparison.md).

`scripts/bench-opensearch.sh 1000000` (`opensearch-plugin/e2e/bench_nodes.py`)
indexes one synthetic corpus into a stock OpenSearch 3.9.0 node and into a node
with the plugin serving the index on the Rust engine
(`indices.engine.accelerated.default: true`) and native search. The nodes run one
after the other, each alone, with a 2 GB heap, on a 4-core, 15 GB container
(2026-11-05).

The corpus: 1,000,000 documents, a body of 20-120 terms and a title of 2-8
terms drawn from a Zipf vocabulary of 200,000 terms (`t0` the most frequent),
a Zipf keyword `tag` (1,000 values), a uniform keyword `category` (50), a
`long`, a `double` and a `date`. One shard, no replica, sent as 200 bulk
requests of 5,000 documents by 4 parallel clients, refresh off until the end.

## Indexing

| | Stock | Plugin (Rust engine) |
|---|---:|---:|
| Bulk indexing | 25.06 s (39,905 docs/s) | 25.5 s (39,222 docs/s) |
| Bulk indexing and the final refresh | 27.46 s | 26.55 s |
| Store after refresh | 484 MiB, 12 segments | 534 MiB, 17 segments |
| Force-merge to one segment | 10.14 s | 7.57 s |

### Memory, measured again on 2026-11-30

These figures replace the node RSS the 2026-11-05 run recorded (plugin 2.70 GiB after search,
stock 2.48 GiB), which predates the allocator and indexing-memory work (mimalloc purge
delay that follows writer calls, bounded writer buffers, the concurrent writer's
flat term arrays). The same corpus, 2 GB heap, 4-core box, one shard, stock and plugin
node one after the other (`bench_nodes.py run ... --rounds 15`, with `/proc/PID/smaps_rollup`
sampled every 5 s):

| | Stock | Plugin |
|---|---:|---:|
| Bulk indexing | 33.2 s (30,100 docs/s) | 20.8 s (48,100 docs/s) |
| Node RSS idle / after load / after search | 2.42 GiB / 2.46 GiB / 2.57 GiB | 2.30 GiB / 2.49 GiB / 2.89 GiB |
| Anonymous (private) memory, idle / after search / peak | 2.38 / 2.45 / 2.47 GiB | 2.30 / 2.35 / 2.51 GiB |
| File-backed memory (mapped index files), after search | about 0.1 GiB | about 0.45 GiB |

Resident size is the same order for both. The plugin's extra 0.3-0.4 GiB after search is
file-backed: the node maps the 9-segment index files and the kernel counts the touched pages in
the process's RSS. It is page cache, shared and reclaimable, and it disappears after the force
merge (2.5 GiB). Private (anonymous) memory is level with stock (lower except for a short peak during the force merge), about 2.4 GiB of which is the
2 GB heap and the JVM itself. Two runs agree to within 0.1 GiB. This is a single-shard,
single-index run: it shows no memory saving, only that the plugin's native allocator and writer
buffers add nothing over the Java ones. Where memory is bounded rather than lower (large
documents, concurrent heavy aggregations, merges) see the memory sweeps in the performance page.

In the first run (2026-11-05) the plugin acknowledged bulk requests at about stock's rate
and was searchable sooner, because its final refresh is short. In the second (2026-11-30) it
indexed 1.6x as fast (48,100 against 30,100 docs/s): stock took longer than in the first run and the
plugin less. Single runs vary by about ±10%; the warm-node comparison with more passes, 1.3x to 1.5x,
is in [the four-baseline report](stock-comparison.md). Each shard writer keeps one buffer per indexing thread
(`ConcurrentIndexWriter`), as Lucene keeps one
`DocumentsWriterPerThread` per thread. A refresh commits without stopping
indexing, and merges run on the writer's own merge threads.

The native library allocates with mimalloc (lucene-ffi's `mimalloc` feature,
on in the plugin build). With glibc's malloc, every JVM thread that indexed
kept its own arena and the memory freed in it: the same load left the node at
4.15 GiB.

## Search

Median REST round trip in milliseconds over 50 requests per shape after 30
warm-up requests, `request_cache=false`, top 10 hits. The merged columns
compare the two engines on the same one-segment index, searched after a
refresh, and are the fair ones; the first pass on each node ran right after
loading, and stock's first pass also overlapped its background merges.
"Plugin, Java search" is the plugin node's index with native search off.

| Request | Stock, merged | Plugin, merged | Ratio | Stock, 12 segments | Plugin, 17 segments | Plugin, Java search |
|---|---:|---:|---:|---:|---:|---:|
| term, frequent (t0) | 3.5 | 2.6 | 1.34× | 7.6 | 5.2 | 3.6 |
| term, mid (t2s) | 2.9 | 2.4 | 1.20× | 4.8 | 4.3 | 3.0 |
| term, rare (t1z4) | 2.8 | 2.5 | 1.13× | 4.0 | 4.3 | 3.0 |
| match OR, 2 frequent | 9.2 | 5.5 | 1.66× | 10.3 | 7.4 | 8.2 |
| match OR, 4 mixed | 4.3 | 3.6 | 1.18× | 6.2 | 5.4 | 5.3 |
| match AND, 2 frequent | 9.1 | 5.3 | 1.71× | 9.9 | 7.4 | 7.2 |
| match AND, frequent + mid | 3.4 | 2.8 | 1.21× | 4.5 | 4.5 | 3.6 |
| match_phrase, 2 frequent | 73.6 | 42.4 | 1.74× | 63.2 | 45.3 | 67.4 |
| multi_match body+title | 5.5 | 4.1 | 1.34× | 9.4 | 5.6 | 7.6 |
| bool match + range filter | 3.7 | 3.5 | 1.06× | 5.4 | 5.2 | 4.0 |
| range on long | 3.4 | 2.7 | 1.25× | 4.0 | 4.5 | 3.3 |
| term on keyword | 2.3 | 2.3 | 1.02× | 3.2 | 3.3 | 2.7 |
| prefix on title | 4.3 | 3.2 | 1.34× | 8.1 | 4.6 | 6.6 |
| match_all, sort by num | 2.9 | 2.7 | 1.08× | 4.4 | 4.4 | 3.3 |
| match, sort by price | 6.4 | 3.0 | 2.14× | 5.2 | 3.6 | 3.8 |
| count, track_total_hits | 2.2 | 2.1 | 1.05× | 2.7 | 2.9 | 3.5 |
| terms agg on category | 2.9 | 2.5 | 1.13× | 4.2 | 3.6 | 3.3 |
| terms agg on tag, filtered | 10.6 | 5.6 | 1.91× | 8.4 | 5.2 | 7.3 |
| date_histogram by month | 2.7 | 2.9 | 0.94× | 4.7 | 6.2 | 4.0 |
| stats on price | 8.5 | 6.0 | 1.41× | 9.5 | 5.4 | 6.6 |

Every request returns the same hit count on both nodes.

After the merge, native search is faster on 19 of the 20 shapes, with a
median of 1.23× and up to 2.14× (`match` sorted by `price`). The one slower
shape is the monthly `date_histogram`, at 0.94×.

At this size a round trip is 3-90 ms and most of it is OpenSearch's own
request handling, so ratios near 1.0 are within the run-to-run spread
(about ±10%). Runs before 2026-11-05 timed the merged pass before a refresh,
so it searched the unmerged segments on both nodes.
