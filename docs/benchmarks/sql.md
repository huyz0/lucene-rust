# SQL: the accelerated endpoint against stock `_plugins/_sql`

If a client already uses SQL, compare the accelerated endpoint
(`POST /_plugins/accelerated/sql`) with stock `/_plugins/_sql`. If you can
also change the request, check the equivalent `_search` timings. The fastest
choice depends on which operations the statement needs.

The 2026-12-01 runs used OpenSearch 3.9.0 and the same data for SQL and the
corresponding stock `/_plugins/_ppl` queries.

## Setup

- 4-core Xeon 2.1 GHz Linux VM, 15 GB. Both nodes run as plain processes, 1 GiB heap, pinned to cores 0-2. The driver runs on core 3.
- One shard, 1,000,000 documents: keyword `uid` (unique), keyword `k` (12 values), long `n` (0-999), text `t` (12 Zipf words). Force-merged to 4 segments. Same data on both nodes (`opensearch-plugin/e2e/bench_sql.py`).
- `opensearch-plugin/e2e/bench_stock_sql.py`: one keep-alive connection, 3 s warm-up, 300 requests (run 1) and 500 requests (run 2) per cell, each endpoint alone on an otherwise idle node. CPU is the node process's user+system time per request. Both nodes were up at the same time, so the other node's idle JVM work is a small noise source.
- Library built from main (`cargo build --profile dist -p lucene-ffi --features mimalloc`).

## Latency (p50, microseconds; run 2, run 1 in brackets)

| Statement | Accelerated SQL | Stock SQL | Stock PPL | Ratio vs stock SQL | Ratio vs stock PPL |
|---|---|---|---|---|---|
| Point read by id | 399 (606) | 2,387 (2,604) | 2,743 (3,397) | 6.0x (4.3x) | 6.9x (5.6x) |
| Text top-10 (`match`) | 1,351 (1,412) | 3,209 (3,408) | 6,181 (5,908) | 2.4x (2.4x) | 4.6x (4.2x) |
| Group by keyword, 4 aggregates | 330 (394) | 2,402 (2,801) | 4,249 (5,084) | 7.3x (7.1x) | 12.9x (12.9x) |
| Filtered group by (`n > 900`) | 1,725 (2,358) | 2,276 (2,612) | 3,954 (4,017) | 1.3x (1.1x) | 2.3x (1.7x) |
| Range count (`n > 900 AND k = 'c03'`) | 1,565 (1,693) | 1,663 (1,711) | 3,348 (3,593) | 1.1x (1.0x) | 2.1x (2.1x) |

For reference, the same statements as `_search` on each node: stock 0.83-2.6 ms, accelerated 0.21-1.6 ms.

## CPU per request (microseconds, run 2)

| Statement | Accelerated SQL | Stock SQL | Ratio |
|---|---|---|---|
| Point read by id | 240 | 2,460 | 10x |
| Text top-10 | 1,060 | 3,320 | 3.1x |
| Group by keyword | 280 | 2,120 | 7.6x |
| Filtered group by | 1,800 | 2,820 | 1.6x |
| Range count | 1,440 | 1,340 | 0.9x |

## Reading the results

- Point reads and keyword group-bys are 6-7x faster than stock SQL and 7-13x faster than PPL, with 8-10x less CPU.
- Text top-10 is 2.4x faster than stock SQL and 4-5x faster than PPL, with 3x less CPU. Most of the time is the search itself.
- The p50 advantage over stock SQL was small for the filtered group-by (1.1–1.3x) and negligible for the range count (1.0–1.1x). The accelerated endpoint takes the general SQL engine for these shapes, so they are slower than the same query as `_search` (range count 1.6 ms against 0.2 ms). A `_search` request is the better choice for them today.
- Run-to-run spread between the two runs is up to 1.5x on the cheapest shapes (point read), so read those ratios as 4-7x.

To compare equivalent results for a smaller example, [run the same grouping through SQL and search](../../site/src/learn/plans.md).
